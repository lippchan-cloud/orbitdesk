// Standalone test for Core Bluetooth delegate decoding. No central, permissions
// or radio.
#import "watch.m"
#include <assert.h>

// The probe intercepts events before they reach the Rust state machine.
char *orbit_ble_step(const char *input) { abort(); }
void orbit_free(char *output) { abort(); }
@interface Probe : ODWatch
@property(copy) NSDictionary *event;
@end
@implementation Probe
- (NSDictionary *)emit:(NSDictionary *)event {
  self.event = event;
  return @{@"data" : @{@"devices" : @[]}};
}
@end

@interface Fixture : NSObject
@property(strong) NSUUID *identifier;
@property(strong) NSArray *services;
@property(copy) NSString *name;
@property NSUInteger queries;
@end
@implementation Fixture
- (void)discoverCharacteristics:(NSArray *)ids forService:(CBService *)service {
  self.queries++;
  assert([ids containsObject:service.characteristics.firstObject.UUID]);
}
@end

static CBMutableService *service(NSString *uuid, NSString *key, NSData *value) {
  CBMutableService *s =
      [[CBMutableService alloc] initWithType:[CBUUID UUIDWithString:uuid]
                                     primary:YES];
  s.characteristics = @[ [[CBMutableCharacteristic alloc]
      initWithType:[CBUUID UUIDWithString:key]
        properties:value ? CBCharacteristicPropertyRead
                         : CBCharacteristicPropertyWriteWithoutResponse
             value:value
       permissions:value ? CBAttributePermissionsReadable
                         : CBAttributePermissionsWriteable] ];
  return s;
}
int main(void) {
  @autoreleasepool {
    Probe *watch = [[Probe alloc] initWithWebView:nil simulated:NO];
    Fixture *fixture = [Fixture new];
    fixture.identifier = [NSUUID UUID];
    CBPeripheral *peer = (id)fixture;
    [watch centralManager:(id)fixture
        didDiscoverPeripheral:peer
            advertisementData:@{CBAdvertisementDataLocalNameKey : @"Speaker"}
                         RSSI:@(-20)];
    assert(watch.event == nil);
    [watch centralManager:(id)fixture
        didDiscoverPeripheral:peer
            advertisementData:@{
              CBAdvertisementDataLocalNameKey : @"COROS NOMAD"
            }
                         RSSI:@(-60)];
    assert([watch.event[@"name"] isEqual:@"COROS NOMAD"]);
    [watch centralManager:(id)fixture
        didDiscoverPeripheral:peer
            advertisementData:@{
              CBAdvertisementDataServiceUUIDsKey : watchServices()
            }
                         RSSI:@(-31)];
    assert([watch.event[@"service"] boolValue]);
    watch.active = peer;
    CBMutableService *control = service(controlService, controlWrite, nil);
    CBMutableService *battery =
        service(@"180F", @"2A19", [NSData dataWithBytes:"\x56" length:1]);
    CBMutableService *info = service(
        @"180A", @"2A24", [@"NOMAD" dataUsingEncoding:NSUTF8StringEncoding]);
    fixture.services = @[ control, battery, info ];
    [watch peripheral:peer didDiscoverServices:nil];
    assert(fixture.queries == 3);
    for (CBService *s in fixture.services)
      [watch peripheral:peer didDiscoverCharacteristicsForService:s error:nil];
    assert([watch.event[@"op"] isEqual:@"profile"]);
    assert([watch.event[@"control"] boolValue] &&
           [watch.event[@"hasBattery"] boolValue] &&
           [watch.event[@"hasInfo"] boolValue]);
    CBMutableCharacteristic *charge = (id)battery.characteristics.firstObject;
    [watch peripheral:peer didUpdateValueForCharacteristic:charge error:nil];
    assert([watch.event[@"battery"] integerValue] == 86);
    [watch peripheral:peer
        didUpdateValueForCharacteristic:info.characteristics.firstObject
                                  error:nil];
    assert([watch.event[@"model"] isEqual:@"NOMAD"]);
    charge.value = [NSData dataWithBytes:"\xff" length:1];
    [watch peripheral:peer didUpdateValueForCharacteristic:charge error:nil];
    assert([watch.event[@"unreadable"] boolValue]);
    [watch peripheral:peer didReadRSSI:@(-42) error:nil];
    assert([watch.event[@"rssi"] integerValue] == -42);
    watch.active = nil;
    [watch peripheral:peer didUpdateValueForCharacteristic:charge error:nil];
    assert([watch.event[@"rssi"] integerValue] == -42);
    puts("Core Bluetooth delegate fixtures OK");
  }
}
