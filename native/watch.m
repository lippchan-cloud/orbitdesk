#import "watch.h"
#import <CoreBluetooth/CoreBluetooth.h>

extern char *orbit_ble_step(const char *);
extern void orbit_free(char *);

static NSString *const controlService = @"6E400001-B5A3-F393-E0A9-77656C6F6F70";
static NSString *const controlWrite = @"6E400002-B5A3-F393-E0A9-77656C6F6F70";
static NSArray<CBUUID *> *watchServices(void) {
  static NSArray *list;
  static dispatch_once_t once;
  dispatch_once(&once, ^{
    list = @[
      [CBUUID UUIDWithString:controlService],
      [CBUUID UUIDWithString:@"6E400001-B5A3-F393-E0A9-E50E24DCCA9E"],
      [CBUUID UUIDWithString:@"6E400001-B5A3-F393-E0A9-77757C7F7F70"]
    ];
  });
  return list;
}

// All Core Bluetooth calls and Rust state transitions run on the main queue.
@interface ODWatch () <CBCentralManagerDelegate, CBPeripheralDelegate>
@property(weak) WKWebView *view;
@property BOOL simulated;
@property BOOL closed;
@property(strong) CBCentralManager *central;
@property(strong) NSMutableDictionary<NSString *, CBPeripheral *> *devices;
@property(strong) CBPeripheral *active;
@property(strong) NSMutableDictionary<NSString *, CBCharacteristic *> *readable;
@property(strong) NSMutableSet<CBService *> *pending;
@property BOOL control;
@property BOOL cancelling;
@property uint64_t lastRevision;
@end

@implementation ODWatch
- (instancetype)initWithWebView:(WKWebView *)view simulated:(BOOL)simulated {
  if ((self = [super init])) {
    self.view = view;
    self.simulated = simulated;
    self.devices = [NSMutableDictionary dictionary];
    self.readable = [NSMutableDictionary dictionary];
    self.pending = [NSMutableSet set];
  }
  return self;
}

// Only user commands cross from the page. Radio and peripheral events are
// native-only.
- (void)handle:(NSString *)op
       request:(id)request
         reply:(void (^)(id, NSString *))reply {
  if (![@[
        @"ble.status", @"ble.scan", @"ble.stop", @"ble.connect",
        @"ble.disconnect", @"ble.refresh"
      ] containsObject:op] ||
      ![request isKindOfClass:NSDictionary.class]) {
    reply(nil, @"无效蓝牙命令");
    return;
  }
  NSString *key =
      [request[@"id"] isKindOfClass:NSString.class] ? request[@"id"] : @"";
  NSDictionary *result =
      [self emit:@{@"op" : [op substringFromIndex:4], @"id" : key}];
  if (!result) {
    reply(nil, @"蓝牙服务不可用");
    return;
  }
  NSData *data = [NSJSONSerialization dataWithJSONObject:@{
    @"code" : result[@"code"],
    @"msg" : result[@"msg"],
    @"data" : result[@"data"]
  }
                                                 options:0
                                                   error:nil];
  reply([[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding],
        nil);
}
- (NSDictionary *)emit:(NSDictionary *)event {
  if (self.closed)
    return nil;
  NSData *data = [NSJSONSerialization dataWithJSONObject:event
                                                 options:0
                                                   error:nil];
  if (!data)
    return nil;
  NSString *input = [[NSString alloc] initWithData:data
                                          encoding:NSUTF8StringEncoding];
  char *raw = orbit_ble_step(input.UTF8String);
  NSDictionary *response = [NSJSONSerialization
      JSONObjectWithData:[NSData dataWithBytes:raw length:strlen(raw)]
                 options:0
                   error:nil];
  orbit_free(raw);
  NSDictionary *snapshot = response[@"data"];
  if ([snapshot isKindOfClass:NSDictionary.class] &&
      [snapshot[@"revision"] unsignedLongLongValue] > self.lastRevision) {
    self.lastRevision = [snapshot[@"revision"] unsignedLongLongValue];
    [self.view callAsyncJavaScript:@"window.orbitBluetooth?.(s)"
                         arguments:@{@"s" : snapshot}
                           inFrame:nil
                    inContentWorld:WKContentWorld.pageWorld
                 completionHandler:nil];
  }
  for (NSDictionary *command in response[@"actions"])
    [self performAction:command];
  return response;
}
- (void)later:(NSDictionary *)event seconds:(double)delay {
  __weak ODWatch *weakSelf = self;
  dispatch_after(
      dispatch_time(DISPATCH_TIME_NOW, (int64_t)(delay * NSEC_PER_SEC)),
      dispatch_get_main_queue(), ^{
        [weakSelf emit:event];
      });
}
// Demo and UI test modes exercise the same Rust state and UI without using the
// radio.
- (void)simulate:(NSString *)op {
  NSString *key = @"demo-9420";
  NSDictionary *fixture = @{
    @"start" : @{@"op" : @"radio", @"state" : @"ready"},
    @"scan" : @{
      @"op" : @"found",
      @"id" : key,
      @"name" : @"COROS NOMAD",
      @"rssi" : @(-55),
      @"service" : @YES
    },
    @"connect" : @{@"op" : @"linked", @"id" : key},
    @"discover" : @{
      @"op" : @"profile",
      @"id" : key,
      @"control" : @YES,
      @"hasBattery" : @YES,
      @"hasInfo" : @YES
    },
    @"read" : @{
      @"op" : @"reading",
      @"id" : key,
      @"battery" : @86,
      @"model" : @"NOMAD",
      @"firmware" : @"3.20.0",
      @"rssi" : @(-51)
    },
    @"cancel" : @{@"op" : @"lost", @"id" : key}
  }[op];
  if (fixture)
    [self later:fixture seconds:0.05];
}
- (void)clearActive {
  CBPeripheral *p = self.active;
  self.active = nil;
  p.delegate = nil;
  if (p && self.central.state == CBManagerStatePoweredOn &&
      (p.state == CBPeripheralStateConnecting ||
       p.state == CBPeripheralStateConnected))
    [self.central cancelPeripheralConnection:p];
  [self.readable removeAllObjects];
  [self.pending removeAllObjects];
  self.control = NO;
  self.cancelling = NO;
}
- (void)close {
  self.closed = YES;
  if (self.central.isScanning)
    [self.central stopScan];
  [self clearActive];
  self.central.delegate = nil;
  self.central = nil;
  [self.devices removeAllObjects];
}
- (void)performAction:(NSDictionary *)command {
  NSString *op = command[@"op"];
  if ([op isEqual:@"timer"]) {
    [self later:@{@"op" : @"timeout", @"generation" : command[@"generation"]}
        seconds:[command[@"seconds"] doubleValue]];
  } else if (self.simulated) {
    [self simulate:op];
  } else if ([op isEqual:@"start"]) {
    if (!self.central) {
      self.central = [[CBCentralManager alloc]
          initWithDelegate:self
                     queue:dispatch_get_main_queue()
                   options:@{CBCentralManagerOptionShowPowerAlertKey : @NO}];
    } else {
      [self centralManagerDidUpdateState:self.central];
    }
  } else if ([op isEqual:@"scan"]) {
    [self.devices removeAllObjects];
    // Some watches only include their name in a later scan response.
    [self.central
        scanForPeripheralsWithServices:nil
                               options:@{
                                 CBCentralManagerScanOptionAllowDuplicatesKey :
                                     @YES
                               }];
    for (CBPeripheral *p in [self.central
             retrieveConnectedPeripheralsWithServices:watchServices()])
      [self found:p name:p.name rssi:nil service:YES];
  } else if ([op isEqual:@"stop"]) {
    if (self.central.state == CBManagerStatePoweredOn &&
        self.central.isScanning)
      [self.central stopScan];
  } else if ([op isEqual:@"connect"]) {
    CBPeripheral *p = self.devices[command[@"id"]];
    if (!p || self.central.state != CBManagerStatePoweredOn ||
        p.state == CBPeripheralStateDisconnecting) {
      [self emit:@{@"op" : @"lost", @"id" : command[@"id"]}];
      return;
    }
    self.active = p;
    p.delegate = self;
    [self.central connectPeripheral:p options:nil];
  } else if ([op isEqual:@"discover"]) {
    [self.active discoverServices:@[
      watchServices().firstObject, [CBUUID UUIDWithString:@"180F"],
      [CBUUID UUIDWithString:@"180A"]
    ]];
  } else if ([op isEqual:@"read"]) {
    [self.active readRSSI];
    for (CBCharacteristic *c in self.readable.allValues)
      [self.active readValueForCharacteristic:c];
  } else if ([op isEqual:@"cancel"]) {
    self.cancelling = YES;
    [self.central cancelPeripheralConnection:self.active];
  } else if ([op isEqual:@"clear"]) {
    [self clearActive];
  }
}
- (void)centralManagerDidUpdateState:(CBCentralManager *)central {
  NSString *state = @"unknown";
  switch (central.state) {
  case CBManagerStatePoweredOn:
    state = @"ready";
    break;
  case CBManagerStatePoweredOff:
    state = @"off";
    break;
  case CBManagerStateUnsupported:
    state = @"unsupported";
    break;
  case CBManagerStateUnauthorized:
    state = CBCentralManager.authorization == CBManagerAuthorizationRestricted
                ? @"restricted"
                : @"denied";
    break;
  case CBManagerStateResetting:
    state = @"resetting";
    break;
  default:
    break;
  }
  if (central.state != CBManagerStatePoweredOn)
    [self.devices removeAllObjects];
  [self emit:@{@"op" : @"radio", @"state" : state}];
}
- (void)found:(CBPeripheral *)p
         name:(NSString *)name
         rssi:(NSNumber *)rssi
      service:(BOOL)service {
  NSString *key = p.identifier.UUIDString;
  NSDictionary *response = [self emit:@{
    @"op" : @"found",
    @"id" : key,
    @"name" : name ?: @"",
    @"service" : @(service),
    @"rssi" : rssi ?: NSNull.null
  }];
  for (NSDictionary *item in response[@"data"][@"devices"]) {
    if ([item[@"id"] isEqual:key]) {
      self.devices[key] = p;
      break;
    }
  }
}
- (void)centralManager:(CBCentralManager *)central
    didDiscoverPeripheral:(CBPeripheral *)p
        advertisementData:(NSDictionary *)data
                     RSSI:(NSNumber *)rssi {
  BOOL known = NO;
  for (NSString *field in @[
         CBAdvertisementDataServiceUUIDsKey,
         CBAdvertisementDataOverflowServiceUUIDsKey
       ]) {
    for (CBUUID *uuid in data[field])
      if ([watchServices() containsObject:uuid])
        known = YES;
  }
  NSString *name = data[CBAdvertisementDataLocalNameKey];
  if (!name.length || (![name.uppercaseString hasPrefix:@"COROS"] &&
                       ![name.uppercaseString hasPrefix:@"NOMAD"]))
    name = p.name;
  if (!known && ![name.uppercaseString hasPrefix:@"COROS"] &&
      ![name.uppercaseString hasPrefix:@"NOMAD"])
    return;
  [self found:p name:name rssi:rssi service:known];
}
- (void)centralManager:(CBCentralManager *)central
    didConnectPeripheral:(CBPeripheral *)p {
  if (self.active != p || self.cancelling) {
    [central cancelPeripheralConnection:p];
    return;
  }
  [self emit:@{@"op" : @"linked", @"id" : p.identifier.UUIDString}];
}
- (void)centralManager:(CBCentralManager *)central
    didFailToConnectPeripheral:(CBPeripheral *)p
                         error:(NSError *)error {
  if (p == self.active && p.state == CBPeripheralStateDisconnected)
    [self emit:@{@"op" : @"lost", @"id" : p.identifier.UUIDString}];
}
- (void)centralManager:(CBCentralManager *)central
    didDisconnectPeripheral:(CBPeripheral *)p
                      error:(NSError *)error {
  if (p == self.active && p.state == CBPeripheralStateDisconnected)
    [self emit:@{@"op" : @"lost", @"id" : p.identifier.UUIDString}];
}

- (void)finishDiscovery:(CBPeripheral *)p {
  if (self.pending.count)
    return;
  [self emit:@{
    @"op" : @"profile",
    @"id" : p.identifier.UUIDString,
    @"control" : @(self.control),
    @"hasBattery" : @(self.readable[@"2A19"] != nil),
    @"hasInfo" : @(self.readable[@"2A24"] || self.readable[@"2A26"])
  }];
}
- (void)peripheral:(CBPeripheral *)p didDiscoverServices:(NSError *)error {
  if (p != self.active || self.cancelling)
    return;
  if (error) {
    [self emit:@{@"op" : @"probeFailed", @"id" : p.identifier.UUIDString}];
    return;
  }
  NSDictionary *wanted = @{
    controlService : @[ [CBUUID UUIDWithString:controlWrite] ],
    @"180F" : @[ [CBUUID UUIDWithString:@"2A19"] ],
    @"180A" :
        @[ [CBUUID UUIDWithString:@"2A24"], [CBUUID UUIDWithString:@"2A26"] ]
  };
  for (CBService *service in p.services) {
    NSArray *ids = wanted[service.UUID.UUIDString];
    if (!ids)
      continue;
    [self.pending addObject:service];
    [p discoverCharacteristics:ids forService:service];
  }
  [self finishDiscovery:p];
}
- (void)peripheral:(CBPeripheral *)p
    didDiscoverCharacteristicsForService:(CBService *)service
                                   error:(NSError *)error {
  if (p != self.active || self.cancelling ||
      ![self.pending containsObject:service])
    return;
  [self.pending removeObject:service];
  if (!error) {
    for (CBCharacteristic *c in service.characteristics) {
      NSString *key = c.UUID.UUIDString;
      if ([service.UUID.UUIDString isEqual:controlService] &&
          [key isEqual:controlWrite]) {
        self.control = (c.properties &
                        (CBCharacteristicPropertyWrite |
                         CBCharacteristicPropertyWriteWithoutResponse)) != 0;
      } else if ((c.properties & CBCharacteristicPropertyRead) &&
                 [@[ @"2A19", @"2A24", @"2A26" ] containsObject:key]) {
        self.readable[key] = c;
      }
    }
  }
  [self finishDiscovery:p];
}
- (void)peripheral:(CBPeripheral *)p
    didUpdateValueForCharacteristic:(CBCharacteristic *)c
                              error:(NSError *)error {
  NSString *key = c.UUID.UUIDString;
  if (p != self.active || self.cancelling || self.readable[key] != c)
    return;
  NSMutableDictionary *event =
      [@{@"op" : @"reading", @"id" : p.identifier.UUIDString} mutableCopy];
  if (!error && c.value.length && c.value.length <= 512) {
    if ([key isEqual:@"2A19"]) {
      uint8_t percent = *(const uint8_t *)c.value.bytes;
      if (c.value.length == 1 && percent <= 100)
        event[@"battery"] = @(percent);
    } else {
      NSString *value = [[NSString alloc] initWithData:c.value
                                              encoding:NSUTF8StringEncoding];
      if (value.length)
        event[[key isEqual:@"2A24"] ? @"model" : @"firmware"] = value;
    }
  }
  if (event.count == 2)
    event[@"unreadable"] = @YES;
  [self emit:event];
}
- (void)peripheral:(CBPeripheral *)p
       didReadRSSI:(NSNumber *)rssi
             error:(NSError *)error {
  if (p != self.active || self.cancelling || error || !rssi)
    return;
  [self emit:@{
    @"op" : @"reading",
    @"id" : p.identifier.UUIDString,
    @"rssi" : rssi
  }];
}
- (void)peripheral:(CBPeripheral *)p
    didModifyServices:(NSArray<CBService *> *)invalidated {
  if (p != self.active || self.cancelling)
    return;
  for (CBService *service in invalidated) {
    if ([@[ controlService, @"180A", @"180F" ]
            containsObject:service.UUID.UUIDString]) {
      [self emit:@{@"op" : @"lost", @"id" : p.identifier.UUIDString}];
      return;
    }
  }
}
@end
