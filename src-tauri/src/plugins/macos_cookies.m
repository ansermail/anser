#import <Foundation/Foundation.h>
#import <WebKit/WebKit.h>

typedef void (*AnserCookieCallback)(void *, const uint8_t *, size_t);

void anser_read_webview_cookies(void *view, void *context, AnserCookieCallback callback) {
    WKWebView *webview = (__bridge WKWebView *)view;
    [webview.configuration.websiteDataStore.httpCookieStore
        getAllCookies:^(NSArray<NSHTTPCookie *> *cookies) {
            NSMutableArray *values = [NSMutableArray array];
            NSDate *now = [NSDate date];
            for (NSHTTPCookie *cookie in cookies) {
                if (cookie.expiresDate && [cookie.expiresDate compare:now] != NSOrderedDescending) {
                    continue;
                }
                [values addObject:@{
                    @"name": cookie.name,
                    @"value": cookie.value,
                    @"domain": cookie.domain,
                    @"path": cookie.path
                }];
            }
            NSData *data = [NSJSONSerialization dataWithJSONObject:values options:0 error:NULL];
            callback(context, data.bytes, data.length);
        }];
}
