#import <AppKit/AppKit.h>
#include <stdbool.h>
#include <stdint.h>

extern char *hx6_mac_drag_write(void *context, uintptr_t index, const char *path);
extern void hx6_mac_drag_free_error(char *error);
extern void hx6_mac_drag_discard(void *context, uintptr_t index);
extern void hx6_mac_drag_fail(void *context, uintptr_t index, const char *message);
extern void hx6_mac_drag_end(void *context, bool dropped);
extern void hx6_mac_drag_free(void *context);

@interface HX6DragSource : NSObject <NSDraggingSource, NSFilePromiseProviderDelegate>
@property(nonatomic, assign) void *context;
@property(nonatomic, strong) NSOperationQueue *queue;
@end

@interface HX6Promise : NSObject
@property(nonatomic, strong) HX6DragSource *source;
@property(nonatomic, copy) NSString *name;
@property(nonatomic, assign) uintptr_t index;
@property(nonatomic, assign) BOOL requested;
@end

@implementation HX6Promise
- (void)dealloc {
    if (!_requested && _source.context != NULL) {
        hx6_mac_drag_discard(_source.context, _index);
    }
}
@end

static NSMutableSet<HX6DragSource *> *activeSources;

@implementation HX6DragSource
- (void)dealloc {
    if (_context != NULL) {
        hx6_mac_drag_free(_context);
    }
}

- (NSDragOperation)draggingSession:(NSDraggingSession *)session
    sourceOperationMaskForDraggingContext:(NSDraggingContext)context {
    (void)session;
    (void)context;
    return NSDragOperationCopy;
}

- (void)draggingSession:(NSDraggingSession *)session
           endedAtPoint:(NSPoint)point
              operation:(NSDragOperation)operation {
    (void)session;
    (void)point;
    hx6_mac_drag_end(self.context, operation != NSDragOperationNone);
    [activeSources removeObject:self];
}

- (NSString *)filePromiseProvider:(NSFilePromiseProvider *)provider
                 fileNameForType:(NSString *)fileType {
    (void)fileType;
    return ((HX6Promise *)provider.userInfo).name;
}

- (NSOperationQueue *)operationQueueForFilePromiseProvider:(NSFilePromiseProvider *)provider {
    (void)provider;
    return self.queue;
}

- (void)filePromiseProvider:(NSFilePromiseProvider *)provider
          writePromiseToURL:(NSURL *)url
          completionHandler:(void (^)(NSError *))completionHandler {
    HX6Promise *promise = provider.userInfo;
    promise.requested = YES;
    NSFileCoordinator *coordinator = [[NSFileCoordinator alloc] initWithFilePresenter:nil];
    __block NSError *writeError = nil;
    __block BOOL invoked = NO;
    NSError *coordinationError = nil;
    [coordinator coordinateWritingItemAtURL:url
                                   options:0
                                     error:&coordinationError
                                byAccessor:^(NSURL *destination) {
        const char *path = destination.fileSystemRepresentation;
        if (path == NULL) {
            writeError = [NSError errorWithDomain:@"Hx6Zip" code:1
                userInfo:@{NSLocalizedDescriptionKey: @"Unable to read the promised file path."}];
            return;
        }
        invoked = YES;
        char *error = hx6_mac_drag_write(self.context, promise.index, path);
        if (error != NULL) {
            NSString *message = [NSString stringWithUTF8String:error];
            hx6_mac_drag_free_error(error);
            writeError = [NSError errorWithDomain:@"Hx6Zip" code:1
                userInfo:@{NSLocalizedDescriptionKey: message ?: @"Unable to extract the promised file."}];
        }
    }];
    NSError *error = coordinationError ?: writeError;
    if (!invoked) {
        if (error == nil) {
            error = [NSError errorWithDomain:@"Hx6Zip" code:1
                userInfo:@{NSLocalizedDescriptionKey: @"Unable to coordinate the destination."}];
        }
        hx6_mac_drag_fail(self.context, promise.index, error.localizedDescription.UTF8String);
    }
    completionHandler(error);
}
@end

void *hx6_mac_drag_capture_event(void) {
    NSEvent *event = NSApp.currentEvent;
    if (event == nil || event.type != NSEventTypeLeftMouseDown) {
        return NULL;
    }
    return (__bridge_retained void *)event;
}

void hx6_mac_drag_release_event(void *event) {
    if (event != NULL) {
        CFRelease(event);
    }
}

bool hx6_mac_drag_begin(void *viewPointer, void *eventPointer,
                        const char *const *names, const uint8_t *directories,
                        uintptr_t count, uintptr_t concurrency, void *context) {
    HX6DragSource *source = [[HX6DragSource alloc] init];
    if (source == nil) {
        hx6_mac_drag_free(context);
        return false;
    }
    source.context = context;
    source.queue = [[NSOperationQueue alloc] init];
    source.queue.maxConcurrentOperationCount = (NSInteger)concurrency;
    NSView *view = (__bridge NSView *)viewPointer;
    NSEvent *event = (__bridge NSEvent *)eventPointer;
    if (view == nil || event == nil || count == 0) {
        return false;
    }

    NSMutableArray<NSDraggingItem *> *items = [NSMutableArray arrayWithCapacity:count];
    NSPoint location = [view convertPoint:event.locationInWindow fromView:nil];
    NSRect frame = NSMakeRect(location.x - 16, location.y - 16, 32, 32);
    for (uintptr_t index = 0; index < count; index++) {
        NSString *name = [NSString stringWithUTF8String:names[index]];
        if (name == nil || name.length == 0) {
            return false;
        }
        HX6Promise *promise = [[HX6Promise alloc] init];
        promise.source = source;
        promise.name = name;
        promise.index = index;
        NSString *type = directories[index] ? @"public.folder" : @"public.data";
        NSFilePromiseProvider *provider =
            [[NSFilePromiseProvider alloc] initWithFileType:type delegate:source];
        provider.userInfo = promise;
        NSDraggingItem *item = [[NSDraggingItem alloc] initWithPasteboardWriter:provider];
        NSImage *image = [[NSWorkspace sharedWorkspace] iconForFileType:type];
        [item setDraggingFrame:frame contents:image];
        [items addObject:item];
    }
    if (activeSources == nil) {
        activeSources = [[NSMutableSet alloc] init];
    }
    [activeSources addObject:source];
    NSDraggingSession *session = [view beginDraggingSessionWithItems:items event:event source:source];
    if (session == nil) {
        [activeSources removeObject:source];
        return false;
    }
    return true;
}
