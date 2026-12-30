#import "watch.h"
#import <Cocoa/Cocoa.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <WebKit/WebKit.h>

// The native shell owns file dialogs. Paths never come from page content.
extern char *orbit_request(const char *, const char *);
extern void orbit_free(char *);
typedef void (^Reply)(id, NSString *);
@interface Host : NSObject <NSApplicationDelegate, WKNavigationDelegate,
                            WKScriptMessageHandlerWithReply>
@property(strong) NSWindow *window;
@property(strong) WKWebView *view;
@property(copy) NSString *html;
@property(strong) dispatch_queue_t work;
@property(strong) ODWatch *watch;
@property BOOL simulated;
@property BOOL smoke;
@property BOOL showcase;
@property int result;
@end

@implementation Host
- (void)finish {
  [NSApp stop:nil];
  [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                      location:NSZeroPoint
                                 modifierFlags:0
                                     timestamp:0
                                  windowNumber:0
                                       context:nil
                                       subtype:0
                                         data1:0
                                         data2:0]
           atStart:YES];
}
- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)app {
  return YES;
}
- (void)applicationWillTerminate:(NSNotification *)notification {
  [self.watch close];
}
- (void)applicationDidFinishLaunching:(NSNotification *)notification {
  self.work = dispatch_queue_create("app.orbitdesk.io", DISPATCH_QUEUE_SERIAL);
  NSMenu *main = [NSMenu new];
  NSMenuItem *appItem = [main addItemWithTitle:@"OrbitDesk"
                                        action:nil
                                 keyEquivalent:@""];
  appItem.submenu = [NSMenu new];
  [appItem.submenu addItemWithTitle:@"隐藏 OrbitDesk"
                             action:@selector(hide:)
                      keyEquivalent:@"h"];
  [appItem.submenu addItemWithTitle:@"退出 OrbitDesk"
                             action:@selector(terminate:)
                      keyEquivalent:@"q"];
  NSMenuItem *edit = [main addItemWithTitle:@"编辑"
                                     action:nil
                              keyEquivalent:@""];
  edit.submenu = [[NSMenu alloc] initWithTitle:@"编辑"];
  [edit.submenu addItemWithTitle:@"撤销"
                          action:@selector(undo:)
                   keyEquivalent:@"z"];
  [edit.submenu addItemWithTitle:@"剪切"
                          action:@selector(cut:)
                   keyEquivalent:@"x"];
  [edit.submenu addItemWithTitle:@"拷贝"
                          action:@selector(copy:)
                   keyEquivalent:@"c"];
  [edit.submenu addItemWithTitle:@"粘贴"
                          action:@selector(paste:)
                   keyEquivalent:@"v"];
  [edit.submenu addItemWithTitle:@"全选"
                          action:@selector(selectAll:)
                   keyEquivalent:@"a"];
  NSApp.mainMenu = main;
  NSRect screen = NSScreen.mainScreen.visibleFrame;
  NSRect bounds = NSMakeRect(0, 0, MIN(1420, screen.size.width - 36),
                             MIN(930, screen.size.height - 64));
  if (self.showcase)
    bounds = NSMakeRect(0, 0, 1300, 900);
  self.window = [[NSWindow alloc]
      initWithContentRect:bounds
                styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
                          NSWindowStyleMaskResizable |
                          NSWindowStyleMaskMiniaturizable
                  backing:NSBackingStoreBuffered
                    defer:NO];
  self.window.title = @"OrbitDesk";
  self.window.releasedWhenClosed = NO;
  self.window.minSize = NSMakeSize(980, 645);
  self.window.appearance =
      [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
  self.window.backgroundColor = [NSColor colorWithWhite:0.07 alpha:1];
  WKWebViewConfiguration *config = [WKWebViewConfiguration new];
  [config.preferences setJavaScriptCanOpenWindowsAutomatically:NO];
  [config.userContentController
      addScriptMessageHandlerWithReply:self
                          contentWorld:WKContentWorld.pageWorld
                                  name:@"orbit"];
  self.view = [[WKWebView alloc] initWithFrame:bounds configuration:config];
  self.view.navigationDelegate = self;
  self.watch = [[ODWatch alloc] initWithWebView:self.view
                                      simulated:self.simulated];
  self.window.contentView = self.view;
  [self.window center];
  if (!self.smoke) {
    [self.window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
  } else {
    [self.window orderBack:nil];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 90 * NSEC_PER_SEC),
                   dispatch_get_main_queue(), ^{
                     fprintf(stderr, "Interface check timed out\n");
                     self.result = 2;
                     [self finish];
                   });
  }
  [self.view loadHTMLString:self.html baseURL:nil];
}
- (void)webView:(WKWebView *)w
    decidePolicyForNavigationAction:(WKNavigationAction *)a
                    decisionHandler:
                        (void (^)(WKNavigationActionPolicy))handler {
  BOOL blank = [a.request.URL.absoluteString isEqualToString:@"about:blank"];
  handler(blank && a.targetFrame.mainFrame ? WKNavigationActionPolicyAllow
                                           : WKNavigationActionPolicyCancel);
}
- (void)capture:(int)index {
  NSArray *names = @[ @"home", @"studio", @"editor", @"bluetooth" ];
  if (index == names.count) {
    [self finish];
    return;
  }
  [self.view
      callAsyncJavaScript:@"return await window.showcase(i)"
                arguments:@{@"i" : @(index)}
                  inFrame:nil
           inContentWorld:WKContentWorld.pageWorld
        completionHandler:^(id value, NSError *error) {
          if (error) {
            self.result = 1;
            [self finish];
            return;
          }
          WKSnapshotConfiguration *config = [WKSnapshotConfiguration new];
          config.snapshotWidth = @1300;
          [self.view
              takeSnapshotWithConfiguration:config
                          completionHandler:^(NSImage *image, NSError *err) {
                            NSString *file = [NSString
                                stringWithFormat:@"demo-%@.png", names[index]];
                            NSBitmapImageRep *bmp = [NSBitmapImageRep
                                imageRepWithData:image.TIFFRepresentation];
                            NSData *data = [bmp
                                representationUsingType:NSBitmapImageFileTypePNG
                                             properties:@{}];
                            if (!data ||
                                ![data
                                    writeToFile:file
                                        options:NSDataWritingWithoutOverwriting
                                          error:nil]) {
                              fprintf(stderr, "Cannot create demo screenshot. "
                                              "Use an empty directory.\n");
                              self.result = 1;
                              [self finish];
                              return;
                            }
                            [self capture:index + 1];
                          }];
        }];
}
- (void)webView:(WKWebView *)web
    didFinishNavigation:(WKNavigation *)navigation {
  if (!self.smoke)
    return;
  if (self.showcase) {
    [self capture:0];
    return;
  }
  [web callAsyncJavaScript:
           @"if (!window.smoke) throw Error(window.bootError||'script "
           @"missing'); return await window.smoke()"
                 arguments:@{}
                   inFrame:nil
            inContentWorld:WKContentWorld.pageWorld
         completionHandler:^(id value, NSError *err) {
           if (err || ![value isKindOfClass:NSString.class]) {
             self.result = 1;
             fprintf(stderr, "WKWebView test failed: %s\n",
                     err.description.UTF8String ?: "missing value");
             [self finish];
             return;
           }
           printf("%s\n", [value UTF8String]);
           [self finish];
         }];
}
- (void)dispatch:(NSString *)input url:(NSURL *)url reply:(Reply)reply {
  dispatch_async(self.work, ^{
    @autoreleasepool {
      char *raw = orbit_request(input.UTF8String, url.path.UTF8String);
      NSString *result = [NSString stringWithUTF8String:raw];
      orbit_free(raw);
      dispatch_async(dispatch_get_main_queue(), ^{
        reply(result, nil);
      });
    }
  });
}
- (void)userContentController:(WKUserContentController *)controller
      didReceiveScriptMessage:(WKScriptMessage *)message
                 replyHandler:(Reply)reply {
  if (!message.frameInfo.mainFrame ||
      ![message.body isKindOfClass:NSString.class]) {
    reply(nil, @"无效消息");
    return;
  }
  NSString *input = message.body;
  NSDictionary *data = [NSJSONSerialization
      JSONObjectWithData:[input dataUsingEncoding:NSUTF8StringEncoding]
                 options:0
                   error:nil];
  if (![data isKindOfClass:NSDictionary.class] ||
      ![data[@"op"] isKindOfClass:NSString.class]) {
    reply(nil, @"无效请求");
    return;
  }
  NSString *op = data[@"op"];
  if ([op hasPrefix:@"ble."]) {
    [self.watch handle:op request:data[@"request"] reply:reply];
    return;
  }
  NSDictionary *ext = @{
    @"route.import" : @"gpx",
    @"route.export" : @"gpx",
    @"face.import" : @"json",
    @"face.export" : @"json",
    @"face.png" : @"png",
    @"activities.csv" : @"csv"
  };
  BOOL folder =
      [op isEqualToString:@"media.scan"] || [op isEqualToString:@"media.copy"];
  if (!ext[op] && !folder) {
    [self dispatch:input url:nil reply:reply];
    return;
  }
  if (self.smoke) {
    reply(nil, @"Smoke tests cannot open dialogs");
    return;
  }
  NSSavePanel *panel;
  if (folder || [op hasSuffix:@".import"]) {
    NSOpenPanel *open = [NSOpenPanel openPanel];
    open.canChooseDirectories = folder;
    open.canChooseFiles = !folder;
    open.allowsMultipleSelection = NO;
    if (folder)
      open.message = [op isEqualToString:@"media.scan"]
                         ? @"选择包含 MP3 的文件夹"
                         : @"选取复制目标目录。同名文件会跳过。";
    panel = open;
  } else {
    panel = [NSSavePanel savePanel];
    panel.nameFieldStringValue =
        [@"OrbitDesk." stringByAppendingString:ext[op]];
  }
  if (!folder)
    panel.allowedContentTypes = @[ [UTType typeWithFilenameExtension:ext[op]] ];
  [panel
      beginSheetModalForWindow:self.window
             completionHandler:^(NSModalResponse response) {
               if (response == NSModalResponseOK && panel.URL.isFileURL) {
                 [self dispatch:input url:panel.URL reply:reply];
               } else {
                 reply(@"{\"code\":499,\"msg\":\"取消\",\"data\":null}", nil);
               }
             }];
}
@end
int orbit_window(const char *page, int smoke, int demo) {
  @autoreleasepool {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:smoke ? NSApplicationActivationPolicyAccessory
                                     : NSApplicationActivationPolicyRegular];
    Host *host = [Host new];
    host.smoke = smoke > 0;
    host.simulated = host.smoke || demo;
    host.showcase = smoke == 2;
    host.html = [NSString stringWithUTF8String:page];
    NSApp.delegate = host;
    [NSApp run];
    return host.result;
  }
}
