#define _POSIX_C_SOURCE 200809L
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/Xatom.h>
#include <stdio.h>
#include <signal.h>
#include <sys/select.h>
#include <unistd.h>
#include <string.h>
static volatile sig_atomic_t stop;
static void done(int sig) { (void)sig; stop=1; }
int main(int argc, char **argv) {
    Display *d=XOpenDisplay(NULL); if(!d) return 1;
    Window root=DefaultRootWindow(d);
    if(argc==2 && !strcmp(argv[1],"cm")) {
        char name[64];snprintf(name,sizeof name,"_NET_WM_CM_S%d",DefaultScreen(d));
        printf("%lu\n",XGetSelectionOwner(d,XInternAtom(d,name,False)));
        XCloseDisplay(d);return 0;
    }
    /* A real wallpaper owner publishes a persistent root pixmap (as feh does).
     * Composite redirects windows to pixmaps; clients must repaint Expose. */
    Pixmap background=XCreatePixmap(d,root,800,600,DefaultDepth(d,DefaultScreen(d)));
    GC gc=XCreateGC(d,background,0,NULL);XSetForeground(d,gc,0xffffff);
    XFillRectangle(d,background,gc,0,0,800,600);XFreeGC(d,gc);
    XSetWindowBackgroundPixmap(d,root,background);
    XChangeProperty(d,root,XInternAtom(d,"_XROOTPMAP_ID",False),XA_PIXMAP,32,PropModeReplace,(unsigned char *)&background,1);
    XChangeProperty(d,root,XInternAtom(d,"ESETROOT_PMAP_ID",False),XA_PIXMAP,32,PropModeReplace,(unsigned char *)&background,1);
    XClearWindow(d,root);
    Window a=XCreateSimpleWindow(d,root,40,60,250,180,0,0,0xffffff);
    Window b=XCreateSimpleWindow(d,root,360,160,230,190,0,0,0x0000ff);
    Window windows[2]={a,b};
    for(int i=0;i<2;i++) {
        XStoreName(d,windows[i],i ? "Fokus Fixture B":"Fokus Fixture A");
        XClassHint cls={"fokus-fixture","FokusFixture"};XSetClassHint(d,windows[i],&cls);
        XSelectInput(d,windows[i],ButtonPressMask|StructureNotifyMask|ExposureMask);
        XMapWindow(d,windows[i]);
    }
    XFlush(d); printf("%lu %lu\n",a,b);fflush(stdout);
    signal(SIGTERM,done);signal(SIGINT,done);
    while(!stop) {
        while(XPending(d)) { XEvent e;XNextEvent(d,&e);
            if(e.type==ButtonPress) { printf("CLICK %lu\n",e.xbutton.window);fflush(stdout); }
            if(e.type==Expose) XClearWindow(d,e.xexpose.window);
        }
        XFlush(d);
        struct timeval tv={0,20000};fd_set fds;FD_ZERO(&fds);FD_SET(ConnectionNumber(d),&fds);
        (void)select(ConnectionNumber(d)+1,&fds,NULL,NULL,&tv);
    }
    XCloseDisplay(d);return 0;
}
