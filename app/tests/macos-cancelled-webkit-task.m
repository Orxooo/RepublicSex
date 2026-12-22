#import <Foundation/Foundation.h>
#import <WebKit/WebKit.h>

@interface HGHCancelledTask : NSObject <WKURLSchemeTask>
@end

@implementation HGHCancelledTask
- (NSURLRequest *)request {
    return [NSURLRequest requestWithURL:[NSURL URLWithString:@"https://example.invalid/"]];
}
- (void)didReceiveResponse:(NSURLResponse *)response { (void)response; }
- (void)didReceiveData:(NSData *)data { (void)data; }
- (void)didFinish {
    [NSException raise:NSInternalInconsistencyException format:@"Task was cancelled"];
}
- (void)didFailWithError:(NSError *)error { (void)error; }
@end
