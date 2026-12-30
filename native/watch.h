#import <WebKit/WebKit.h>

@interface ODWatch : NSObject
- (instancetype)initWithWebView:(WKWebView *)view simulated:(BOOL)simulated;
- (void)handle:(NSString *)op
       request:(id)request
         reply:(void (^)(id, NSString *))reply;
- (void)close;
@end
