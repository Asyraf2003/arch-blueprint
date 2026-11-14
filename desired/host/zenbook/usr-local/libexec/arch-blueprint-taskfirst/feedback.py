"""Experimental RTT/load feedback. No I/O, persistence, app or network profiles.

Rates are Mbps; None means unlimited. A caller must actually apply returned
rates and release its owned caps on exceptions. This module performs no I/O.
"""
from collections import deque
import math
import statistics


class Feedback:
    def __init__(self):
        self.rates=(None,None)
        self.baseline=None
        self.phase='OBSERVE'
        self.reason='WAIT_MEASUREMENT'
        self.samples=deque(maxlen=4)
        self.high=0
        self.next_change=0
        self.probe_until=0
        self.probe_started=0
        self.probe_reference=None
        self.retry_at=0
        self.idle_since=None
        self.last_now=None
        self.relief_until=None
        self.relief_reference=None

    @staticmethod
    def bounded(rate):
        return max(.256,min(2500.,rate))

    def release(self,reason,keep_baseline=False):
        self.rates=(None,None)
        if not keep_baseline:self.baseline=None
        self.phase='TRACK' if self.baseline is not None else 'OBSERVE'
        self.reason=reason
        self.samples.clear()
        self.high=0
        self.relief_until=None
        self.relief_reference=None
        return self.rates

    def load_active(self,rx,tx=0.):
        # A cap below the normal idle threshold must not classify itself idle.
        return any(load>=self.activity_threshold(cap)
                   for cap,load in zip(self.rates,(rx,tx)))

    @staticmethod
    def activity_threshold(cap):
        return min(.5,cap*.5) if cap is not None else .5

    def idle(self,now):
        # HTTP/video bursts have gaps: require sustained low load, not one tick.
        if self.idle_since is None:self.idle_since=now
        if now-self.idle_since>=3:
            return self.release('IDLE; bypass',keep_baseline=True)
        if self.phase=='CALIBRATE' and now>=self.probe_until:
            self.retry_at=now+60
            return self.release('UNAVAILABLE_BASELINE; probe did not help; bypass')
        self.reason='BURST_GAP; no probe; waiting for sustained idle'
        return self.rates

    def sample(self,now,rtt,rx,tx=0.):
        if not all(math.isfinite(x) and x>=0 for x in (now,rx,tx)):
            raise ValueError('invalid feedback time/load')
        if self.last_now is not None and now<=self.last_now:
            raise ValueError('feedback clock did not advance')
        self.last_now=now
        if rtt is None:
            self.retry_at=now+10
            return self.release('UNAVAILABLE_MEASUREMENT; bypass')
        if not math.isfinite(rtt) or not 0<=rtt<=60000:
            raise ValueError('invalid RTT')
        loads=(rx,tx)
        peak=max(loads)
        if not self.load_active(*loads):
            calibrating=self.phase=='CALIBRATE'
            self.idle(now)
            # A congested gap during calibration is not a clean baseline.
            if not calibrating and (rtt<=15 or now-self.idle_since>=3):
                self.baseline=rtt if self.baseline is None else min(self.baseline,rtt)
            return self.rates
        self.idle_since=None
        if now<self.retry_at:
            self.reason='WAIT_RETRY; bypass'
            return self.rates
        self.samples.append(rtt)

        if self.phase=='CALIBRATE':
            # Allow the pre-existing upstream queue to drain before deciding.
            improved=(self.probe_reference-statistics.median(self.samples)>=
                      max(5.,self.probe_reference*.10))
            if now-self.probe_started>=2 and len(self.samples)>=3 and improved:
                self.baseline=min(self.samples)
                self.phase='TRACK'
                self.reason='BASELINE_LEARNED'
                self.next_change=now+1
            elif now>=self.probe_until:
                self.retry_at=now+60
                return self.release('UNAVAILABLE_BASELINE; probe did not help; bypass')
            return self.rates

        if self.baseline is None:
            if len(self.samples)<2:
                self.reason='OBSERVE_STARTUP'
                return self.rates
            observed=statistics.median(self.samples)
            if observed<=15:
                self.baseline=min(self.samples)
                self.phase='TRACK'
                self.reason='LOW_DELAY_BASELINE'
            else:
                # An already-loaded first measurement is not a clean baseline.
                # Bounded causal probe: reduce existing heavy directions briefly;
                # keep it only if measured latency actually improves.
                self.rates=tuple(self.bounded(load*.60) if load>=max(.5,peak*.20)
                                 else None for load in loads)
                self.phase='CALIBRATE'
                self.reason='BOUNDED_STARTUP_PROBE'
                self.probe_started=now
                self.probe_until=now+6
                self.probe_reference=observed
                self.samples.clear()
                return self.rates

        self.baseline=min(self.baseline,rtt)
        extra=rtt-self.baseline
        if self.relief_until is not None:
            improved=(self.relief_reference-statistics.median(self.samples)>=
                      max(5.,self.relief_reference*.10))
            if improved:
                self.relief_until=None
                self.relief_reference=None
            elif now>=self.relief_until:
                self.retry_at=now+60
                return self.release('UNAVAILABLE_NO_RELIEF; bypass')
        self.high=self.high+1 if extra>15 else 0
        if self.high>=2 and now>=self.next_change:
            if self.relief_until is None:
                self.relief_until=now+6
                self.relief_reference=rtt
            self.rates=tuple(self.bounded(min(cap*.87 if cap is not None else load*.87,load*.93))
                             if load>=max(self.activity_threshold(cap),peak*.20) else None
                             for cap,load in zip(self.rates,loads))
            self.reason='REDUCE_DELAY'
            self.next_change=now+2
            self.high=0
        elif extra<8 and now>=self.next_change:
            updated=tuple(self.bounded(cap*1.08+.05) if cap is not None and load>=cap*.80
                          else cap for cap,load in zip(self.rates,loads))
            if updated!=self.rates:
                self.rates=updated
                self.reason='EXPLORE_CAPACITY'
                self.next_change=now+1
        return self.rates
