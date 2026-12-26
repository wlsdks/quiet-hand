// Loaded only into the re-signed test copies. Keeps a copy inside its throwaway home:
//  - preferences are read and written in-process below CFFIXED_USER_HOME (otherwise cfprefsd
//    writes them to the real ~/Library/Preferences)
//  - the app-group folder is below that home too
//  - the copy never asks macOS for notification permission
//  - with KEEP_DRAWING=1 a WebKit page goes on drawing (and keeps its accessibility tree) while other
//    windows cover it; without it WebKit stops the page as long as it is covered
// It does not touch windows, controls, events or accessibility.
#import <Foundation/Foundation.h>
#import <WebKit/WebKit.h>
#import <objc/runtime.h>
#include <pwd.h>
extern void _CFPrefsSetDirectModeEnabled(BOOL);
static struct passwd *fix(struct passwd *p){ const char *h = getenv("CFFIXED_USER_HOME"); if (p && h) p->pw_dir = (char *)h; return p; }
static struct passwd *my_uid(uid_t u){ return fix(getpwuid(u)); }
static struct passwd *my_nam(const char *n){ return fix(getpwnam(n)); }
static int my_uid_r(uid_t u, struct passwd *p, char *b, size_t n, struct passwd **r){ int e = getpwuid_r(u,p,b,n,r); if (!e && r && *r) fix(*r); return e; }
#define I(n,o) __attribute__((used)) static struct { const void *a, *b; } _i_##o __attribute__((section("__DATA,__interpose"))) = { (void *)n, (void *)o };
I(my_uid,getpwuid) I(my_nam,getpwnam) I(my_uid_r,getpwuid_r)
static void auth(id self, SEL _c, NSUInteger o, void (^done)(BOOL, NSError *)) { if (done) done(NO, nil); }
static NSURL *group(id self, SEL _c, NSString *g) {
  NSString *p = [NSString stringWithFormat:@"%s/Library/Group Containers/%@", getenv("CFFIXED_USER_HOME"), g];
  [[NSFileManager defaultManager] createDirectoryAtPath:p withIntermediateDirectories:YES attributes:nil error:nil];
  return [NSURL fileURLWithPath:p isDirectory:YES]; }
static void rep(const char *c, SEL s, IMP i) { Class k = objc_getClass(c); Method m = k ? class_getInstanceMethod(k, s) : NULL; if (m) method_setImplementation(m, i); }
@interface WKWebView (P) - (void)_setWindowOcclusionDetectionEnabled:(BOOL)b; @end
static IMP oldMove;
static void moved(id s, SEL c) { ((void (*)(id, SEL))oldMove)(s, c); if ([s respondsToSelector:@selector(_setWindowOcclusionDetectionEnabled:)]) [s _setWindowOcclusionDetectionEnabled:NO]; }
__attribute__((constructor)) static void go(void) {
  if (!getenv("CFFIXED_USER_HOME")) return;
  _CFPrefsSetDirectModeEnabled(YES);
  rep("UNUserNotificationCenter", @selector(requestAuthorizationWithOptions:completionHandler:), (IMP)auth);
  rep("NSFileManager", @selector(containerURLForSecurityApplicationGroupIdentifier:), (IMP)group);
  if (getenv("KEEP_DRAWING")) { Class k = objc_getClass("WKWebView"); SEL s = @selector(viewDidMoveToWindow); Method m = k ? class_getInstanceMethod(k, s) : NULL;
    if (m) { oldMove = method_getImplementation(m); if (!class_addMethod(k, s, (IMP)moved, "v@:")) method_setImplementation(m, (IMP)moved); } }
}
