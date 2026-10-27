#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/Xatom.h>
#include <X11/extensions/Xcomposite.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <time.h>

int main(int argc, char **argv) {
    (void)argv;
    Display *d = XOpenDisplay(NULL);
    if (!d) return 2;
    Window root = DefaultRootWindow(d);
    if (argc > 1) {
        Window overlay = XCompositeGetOverlayWindow(d, root);
        XImage *img = XGetImage(d, overlay, 0, 0, 320, 200, AllPlanes, ZPixmap);
        if (!img) return 3;
        for (int y=0; y<200; y++) for (int x=0; x<320; x++) {
            unsigned long pixel = XGetPixel(img,x,y);
            fwrite(&pixel, sizeof(pixel), 1, stdout);
        }
        XDestroyImage(img); XCloseDisplay(d); return 0;
    }
    Pixmap wallpaper = XCreatePixmap(d, root, 320, 200, DefaultDepth(d, DefaultScreen(d)));
    GC wallpaper_gc = XCreateGC(d, wallpaper, 0, NULL);
    for (int y=0; y<200; y++) for (int x=0; x<320; x++) {
        XSetForeground(d, wallpaper_gc, (((x+31)%255)<<16)|(((y+19)%255)<<8)|0x39);
        XDrawPoint(d, wallpaper, wallpaper_gc, x, y);
    }
    Atom property = XInternAtom(d, "_XROOTPMAP_ID", False);
    XChangeProperty(d, root, property, XA_PIXMAP, 32, PropModeReplace, (unsigned char *)&wallpaper, 1);
    XSetWindowBackgroundPixmap(d, root, wallpaper);
    XClearWindow(d, root);
    Window w = XCreateSimpleWindow(d, root, 40, 40, 80, 60, 0, 0, 0);
    XSelectInput(d, w, ExposureMask);
    XStoreName(d, w, "OLED isolated render test");
    XMapWindow(d, w);
    XSync(d, False);
    GC gc = XCreateGC(d, w, 0, NULL);
    printf("READY\n"); fflush(stdout);
    time_t end = time(NULL)+45;
    while (time(NULL)<end) {
        if (XPending(d)) {
            XEvent ev;
            XNextEvent(d, &ev);
            if (ev.type==Expose) {
                for (int y=0; y<60; y++) for(int x=0; x<80; x++) {
                    XSetForeground(d, gc, ((x+17)<<16)|((y+21)<<8)|0x5d);
                    XDrawPoint(d,w,gc,x,y);
                }
                XFlush(d);
            }
        } else usleep(10000);
    }
    XCloseDisplay(d);
    return 0;
}
