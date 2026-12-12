// PDFKit is used for reading only. No PDF object or original stream is ever
// given to the writer. These functions run on one import thread per document.
#import <PDFKit/PDFKit.h>
#import <CoreGraphics/CoreGraphics.h>

typedef struct {
    size_t width, height;
    double pointsWide, pointsHigh;
    CGAffineTransform matrix;
} TKPage;

void *tk_open(const uint8_t *bytes, size_t size, size_t *count) {
    @autoreleasepool {
        @try {
            NSData *data = [NSData dataWithBytes:bytes length:size];
            PDFDocument *doc = [[PDFDocument alloc] initWithData:data];
            if (!doc || doc.isEncrypted || doc.isLocked || !doc.pageCount) return NULL;
            *count = doc.pageCount;
            return (__bridge_retained void *)doc;
        } @catch (NSException *e) { return NULL; }
    }
}

void tk_close(void *handle) {
    @autoreleasepool { (void)CFBridgingRelease(handle); }
}

// The dimensions, raster and proposed rectangles share the same crop and rotation.
bool tk_size(void *handle, size_t index, TKPage *out) {
    @autoreleasepool {
        @try {
            PDFPage *page = [(__bridge PDFDocument *)handle pageAtIndex:index];
            CGPDFPageRef ref = page.pageRef;
            if (!ref) return false;
            CGRect r = CGRectIntersection(CGPDFPageGetBoxRect(ref,kCGPDFCropBox),
                                          CGPDFPageGetBoxRect(ref,kCGPDFMediaBox));
            if (CGRectIsEmpty(r) || CGRectIsInfinite(r)) return false;
            bool turn = CGPDFPageGetRotationAngle(ref) % 180 != 0;
            double w = turn ? r.size.height : r.size.width;
            double h = turn ? r.size.width : r.size.height;
            if (!(w >= 1 && h >= 1 && w <= 14400 && h <= 14400)) return false;
            double scale = fmin(3.0, 4000.0 / fmax(w,h));
            size_t width = (size_t)ceil(w*scale), height = (size_t)ceil(h*scale);
            CGRect canvas = CGRectMake(0,0,width,height);
            CGAffineTransform map = CGPDFPageGetDrawingTransform(ref,kCGPDFCropBox,canvas,0,true);
            // Normalize even if Quartz only centered the page at its original size.
            CGRect placed = CGRectApplyAffineTransform(r,map);
            if (CGRectIsEmpty(placed) || CGRectIsInfinite(placed)) return false;
            double sx = width/placed.size.width, sy = height/placed.size.height;
            CGAffineTransform fit = CGAffineTransformMake(sx,0,0,sy,-placed.origin.x*sx,-placed.origin.y*sy);
            map = CGAffineTransformConcat(map,fit);
            *out = (TKPage){width,height,w,h,map};
            return true;
        } @catch (NSException *e) { return false; }
    }
}

bool tk_render(void *handle, size_t index, const TKPage *spec, uint8_t *rgba, size_t size) {
    @autoreleasepool {
        if (!spec->width || !spec->height || size != spec->width*spec->height*4) return false;
        CGColorSpaceRef color = CGColorSpaceCreateDeviceRGB();
        CGContextRef ctx = CGBitmapContextCreate(rgba,spec->width,spec->height,8,spec->width*4,
                                               color,kCGBitmapByteOrder32Big|kCGImageAlphaNoneSkipLast);
        CGColorSpaceRelease(color);
        if (!ctx) return false;
        @try {
            CGPDFPageRef ref = [[(__bridge PDFDocument *)handle pageAtIndex:index] pageRef];
            if (!ref) return false;
            CGContextSetRGBFillColor(ctx,1,1,1,1);
            CGContextFillRect(ctx,CGRectMake(0,0,spec->width,spec->height));
            CGContextConcatCTM(ctx,spec->matrix);
            CGContextDrawPDFPage(ctx,ref);
            CGContextFlush(ctx);
            return true;
        } @catch (NSException *e) { return false; }
          @finally { CGContextRelease(ctx); }
    }
}

size_t tk_text(void *handle, size_t index, uint8_t *out, size_t max) {
    @autoreleasepool {
        @try {
            NSString *s = [[(__bridge PDFDocument *)handle pageAtIndex:index] string];
            if (!s.length || s.length > max) return 0;
            NSData *data = [s dataUsingEncoding:NSUTF8StringEncoding];
            if (data.length > max) return 0;
            [data getBytes:out length:data.length];
            return data.length;
        } @catch (NSException *e) { return 0; }
    }
}

bool tk_bounds(void *handle, size_t index, const TKPage *spec, size_t start, size_t length, double *box) {
    @autoreleasepool {
        @try {
            PDFPage *page = [(__bridge PDFDocument *)handle pageAtIndex:index];
            PDFSelection *selection = [page selectionForRange:NSMakeRange(start,length)];
            if (!selection) return false;
            CGRect r = CGRectApplyAffineTransform([selection boundsForPage:page],spec->matrix);
            if (CGRectIsEmpty(r) || CGRectIsInfinite(r)) return false;
            box[0] = CGRectGetMinX(r); box[1] = spec->height-CGRectGetMaxY(r);
            box[2] = CGRectGetMaxX(r); box[3] = spec->height-CGRectGetMinY(r);
            return true;
        } @catch (NSException *e) { return false; }
    }
}
