/* X11 Target Mode: four click-through black rectangles, native compositor.
 * No pixel capture, input grab, gamma, brightness or WM configuration writes. */
#define _POSIX_C_SOURCE 200809L
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <X11/Xutil.h>
#include <X11/extensions/shape.h>
#include <X11/extensions/Xrandr.h>
#include <sys/select.h>
#include <sys/prctl.h>
#include <sys/wait.h>
#include <unistd.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <time.h>

typedef struct { int x, y, w, h; } Rect;
static volatile sig_atomic_t stopping;
static int xerror(Display *d, XErrorEvent *e) { (void)d; (void)e; return 0; }
static void stop(int sig) { (void)sig; stopping = 1; }
static int min(int a, int b) { return a < b ? a : b; }
static int max(int a, int b) { return a > b ? a : b; }

/* Nonoverlapping partition of screen minus the clipped active frame. */
int outside(Rect s, Rect h, Rect out[4]) {
    if (s.w <= 0 || s.h <= 0 || h.w <= 0 || h.h <= 0) return 0;
    int x1 = max(s.x, min(s.x+s.w, h.x));
    int y1 = max(s.y, min(s.y+s.h, h.y));
    int x2 = max(s.x, min(s.x+s.w, h.x+h.w));
    int y2 = max(s.y, min(s.y+s.h, h.y+h.h));
    if (x2 <= x1 || y2 <= y1) { out[0] = s; return 1; }
    Rect r[4] = {{s.x,s.y,s.w,y1-s.y}, {s.x,y2,s.w,s.y+s.h-y2},
                 {s.x,y1,x1-s.x,y2-y1}, {x2,y1,s.x+s.w-x2,y2-y1}};
    int n=0;
    for (int i=0; i<4; i++) if (r[i].w > 0 && r[i].h > 0) out[n++]=r[i];
    return n;
}

static unsigned long *property(Display *d, Window w, Atom a, Atom type, unsigned long *n) {
    Atom actual; int format; unsigned long after; unsigned char *data=NULL;
    *n=0;
    if (XGetWindowProperty(d,w,a,0,32,False,type,&actual,&format,n,&after,&data)
        != Success || actual != type || format != 32) {
        if(data) XFree(data);
        *n=0; return NULL;
    }
    return (unsigned long *)data;
}

static Window active_frame(Display *d, Window root, Rect *r) {
    unsigned long n=0;
    unsigned long *p=property(d,root,XInternAtom(d,"_NET_ACTIVE_WINDOW",False),XA_WINDOW,&n);
    Window w=(p && n) ? p[0] : None; if(p) XFree(p);
    if (!w || w==root) return None;
    XWindowAttributes a;
    if (!XGetWindowAttributes(d,w,&a) || a.map_state != IsViewable || a.root != root) return None;
    p=property(d,w,XInternAtom(d,"_NET_WM_WINDOW_TYPE",False),XA_ATOM,&n);
    Atom desktop=XInternAtom(d,"_NET_WM_WINDOW_TYPE_DESKTOP",False);
    Atom dock=XInternAtom(d,"_NET_WM_WINDOW_TYPE_DOCK",False);
    int excluded=0;
    for(unsigned long i=0; p && i<n; i++) if(p[i]==desktop || p[i]==dock) excluded=1;
    if(p) XFree(p);
    if(excluded) return None;
    int x,y; Window child;
    if (!XTranslateCoordinates(d,w,root,0,0,&x,&y,&child)) return None;
    int l=0,rr=0,t=0,b=0;
    p=property(d,w,XInternAtom(d,"_NET_FRAME_EXTENTS",False),XA_CARDINAL,&n);
    if(p && n==4 && p[0]<4096 && p[1]<4096 && p[2]<4096 && p[3]<4096) {
        l=p[0]; rr=p[1]; t=p[2]; b=p[3];
    }
    if(p) XFree(p);
    *r=(Rect){x-l,y-t,a.width+l+rr,a.height+t+b};
    return w;
}

static int primary(Display *d, Window root, Rect *r) {
    int n=0; XRRMonitorInfo *m=XRRGetMonitors(d,root,True,&n);
    int selected=-1;
    for(int i=0;i<n;i++) if(m[i].primary) { selected=i; break; }
    if(selected<0 && n==1) selected=0;
    if(selected>=0) *r=(Rect){m[selected].x,m[selected].y,m[selected].width,m[selected].height};
    if(m) XRRFreeMonitors(m);
    return selected>=0 && r->w>0 && r->h>0;
}

static void status(const char *path, const char *phase, const char *reason,
                   pid_t comp, Window cm, Window active, Rect screen, Rect rects[4], int count) {
    char temp[4096];
    if(snprintf(temp,sizeof temp,"%s.tmp",path)>=(int)sizeof temp) return;
    FILE *f=fopen(temp,"w"); if(!f) return;
    struct timespec now; clock_gettime(CLOCK_MONOTONIC,&now);
    fprintf(f,"{\"phase\":\"%s\",\"reason\":\"%s\",\"pid\":%ld,\"compositor_pid\":%ld,"
              "\"compositor_owner\":%lu,\"active\":%lu,\"updated\":%.6f,"
              "\"screen\":[%d,%d,%d,%d],\"rects\":[",phase,reason,(long)getpid(),(long)comp,
              cm,active,now.tv_sec+now.tv_nsec/1e9,screen.x,screen.y,screen.w,screen.h);
    for(int i=0;i<count;i++) fprintf(f,"%s[%d,%d,%d,%d]",i?",":"",rects[i].x,rects[i].y,rects[i].w,rects[i].h);
    fprintf(f,"]}\n");
    if(fclose(f)==0) (void)rename(temp,path);
}

int main(int argc, char **argv) {
    if(argc!=5) { fprintf(stderr,"private helper: DISPLAY TOKEN STATUS CONFIG\n"); return 2; }
    (void)argv[2];
    signal(SIGTERM,stop); signal(SIGINT,stop); signal(SIGHUP,stop);
    Display *d=XOpenDisplay(argv[1]);
    if(!d) { fprintf(stderr,"UNAVAILABLE: X11 tidak dapat dibuka\n"); return 1; }
    XSetErrorHandler(xerror);
    Window root=DefaultRootWindow(d), win[4]={0}, cm=0, active=0;
    Rect screen={0}, rects[4]={{0}}, previous[4]={{0}};
    int count=0, prev_count=-1, code=1, major=0,minor=0,ev=0,err=0;
    pid_t comp=0; const char *reason="startup belum selesai";
    if(!XShapeQueryExtension(d,&ev,&err) || !XShapeQueryVersion(d,&major,&minor)
       || (major==1 && minor<1)) { reason="XShape Input tidak tersedia"; goto cleanup; }
    int rr_major=1,rr_minor=5;
    if(!XRRQueryExtension(d,&ev,&err) || !XRRQueryVersion(d,&rr_major,&rr_minor)
       || rr_major<1 || (rr_major==1 && rr_minor<5)) { reason="RandR monitor API tidak tersedia"; goto cleanup; }
    char selection[64]; snprintf(selection,sizeof selection,"_NET_WM_CM_S%d",DefaultScreen(d));
    Atom cm_atom=XInternAtom(d,selection,False);
    cm=XGetSelectionOwner(d,cm_atom);
    fprintf(stderr,"display=%s compositor selection=%s owner=%lu\n",argv[1],selection,cm);
    if(!cm) {
        pid_t parent=getpid(); comp=fork();
        if(comp<0) { comp=0; reason="gagal membuat compositor"; goto cleanup; }
        if(comp==0) {
            /* A killed worker must not leave its private compositor behind. */
            signal(SIGTERM,SIG_DFL);
            prctl(PR_SET_PDEATHSIG,SIGTERM);
            if(getppid()!=parent) _exit(1);
            setenv("DISPLAY",argv[1],1);
            execlp("picom","picom","--config",argv[4],(char *)NULL); _exit(127);
        }
        for(int i=0;i<100 && !stopping;i++) {
            int ws; if(waitpid(comp,&ws,WNOHANG)==comp) { comp=0; reason="picom gagal start"; goto cleanup; }
            cm=XGetSelectionOwner(d,cm_atom);
            if(cm) break;
            struct timespec pause={0,30000000}; nanosleep(&pause,NULL);
        }
        if(!cm || stopping) { reason="compositor belum siap"; goto cleanup; }
    }
    for(int i=0;i<4;i++) {
        XSetWindowAttributes a={0}; a.override_redirect=True; a.background_pixel=BlackPixel(d,DefaultScreen(d));
        win[i]=XCreateWindow(d,root,0,0,1,1,0,CopyFromParent,InputOutput,CopyFromParent,
                             CWOverrideRedirect|CWBackPixel,&a);
        XClassHint cls={"blueprint-fokus","BlueprintFokus"}; XSetClassHint(d,win[i],&cls);
        XStoreName(d,win[i],"fokus overlay (click-through)");
        unsigned long opacity=0xd9999999UL, pid=getpid(); /* 85% black, 15% background remains. */
        XChangeProperty(d,win[i],XInternAtom(d,"_NET_WM_WINDOW_OPACITY",False),XA_CARDINAL,32,
                        PropModeReplace,(unsigned char *)&opacity,1);
        XChangeProperty(d,win[i],XInternAtom(d,"_NET_WM_PID",False),XA_CARDINAL,32,
                        PropModeReplace,(unsigned char *)&pid,1);
        XShapeCombineRectangles(d,win[i],ShapeInput,0,0,NULL,0,ShapeSet,Unsorted);
    }
    XSelectInput(d,root,PropertyChangeMask|SubstructureNotifyMask|StructureNotifyMask);
    XRRSelectInput(d,root,RRScreenChangeNotifyMask|RRCrtcChangeNotifyMask|RROutputChangeNotifyMask);
    while(!stopping) {
        if(comp) { int ws; if(waitpid(comp,&ws,WNOHANG)==comp) { comp=0; reason="compositor berhenti"; goto cleanup; } }
        Window current_cm=XGetSelectionOwner(d,cm_atom);
        if(current_cm!=cm) { fprintf(stderr,"compositor owner changed %lu -> %lu\n",cm,current_cm); reason="pemilik compositor berubah atau hilang"; goto cleanup; }
        if(!primary(d,root,&screen)) { reason="monitor utama tidak dapat ditentukan"; goto cleanup; }
        Rect hole={0}; Window next=active_frame(d,root,&hole);
        count=next ? outside(screen,hole,rects) : 0;
        int changed=next!=active || count!=prev_count || memcmp(rects,previous,(size_t)count*sizeof(Rect))!=0;
        active=next;
        if(changed) {
            for(int i=0;i<4;i++) {
                if(i<count) {
                    XMoveResizeWindow(d,win[i],rects[i].x,rects[i].y,rects[i].w,rects[i].h);
                    XMapRaised(d,win[i]);
                } else XUnmapWindow(d,win[i]);
            }
            memcpy(previous,rects,(size_t)count*sizeof(Rect)); prev_count=count;
        }
        XFlush(d);
        status(argv[3],"READY","",comp,cm,active,screen,rects,count);
        fd_set fds; FD_ZERO(&fds); FD_SET(ConnectionNumber(d),&fds);
        struct timeval timeout={0,500000};
        if(!XPending(d)) (void)select(ConnectionNumber(d)+1,&fds,NULL,NULL,&timeout);
        int raise=0;
        while(XPending(d)) {
            XEvent e; XNextEvent(d,&e);
            if(e.type==PropertyNotify && e.xproperty.atom==XInternAtom(d,"_NET_CLIENT_LIST_STACKING",False)) raise=1;
        }
        if(raise) for(int i=0;i<count;i++) XRaiseWindow(d,win[i]);
    }
    code=0; reason="";
cleanup:
    for(int i=0;i<4;i++) if(win[i]) XDestroyWindow(d,win[i]);
    XSync(d,False);
    if(comp) {
        int ws;
        if(waitpid(comp,&ws,WNOHANG)==0) { kill(comp,SIGTERM); (void)waitpid(comp,&ws,0); }
    }
    status(argv[3],code ? "FAILED":"STOPPED",reason,0,0,0,screen,rects,0);
    XCloseDisplay(d);
    return code;
}
