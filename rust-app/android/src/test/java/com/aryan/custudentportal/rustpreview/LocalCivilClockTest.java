package com.aryan.custudentportal.rustpreview;

import java.time.Instant;
import java.util.Calendar;
import java.util.TimeZone;

/** Fixed fixture calendars only; production reads the real phone Calendar instance. */
public final class LocalCivilClockTest {
    private static int assertions;
    private static void check(boolean ok, String what) {
        assertions++;
        if (!ok) throw new AssertionError(what);
    }

    private static LocalCivilClock at(String instant, String zone) {
        Calendar cal = Calendar.getInstance(TimeZone.getTimeZone(zone));
        cal.setTimeInMillis(Instant.parse(instant).toEpochMilli());
        return LocalCivilClock.read(cal);
    }

    public static void main(String[] args) {
        LocalCivilClock monday = at("2024-01-01T23:59:59.900Z", "UTC");
        LocalCivilClock tuesday = at("2024-01-02T00:00:00Z", "UTC");
        check(monday.isoDay == 1 && monday.minuteOfDay == 1439, "ISO Monday and final civil minute");
        check(monday.untilMinuteTick == 100, "next minute boundary in milliseconds");
        check(tuesday.isoDay == 2 && tuesday.minuteOfDay == 0, "midnight advances weekday");
        check(!monday.sameMinute(tuesday), "midnight invalidates timetable snapshot");
        check(at("2024-01-07T12:00:00Z", "UTC").isoDay == 7, "ISO Sunday is seven");
        check(at("2024-01-01T18:35:00Z", "Asia/Kolkata").minuteOfDay == 5, "device local zone, not UTC");
        check(at("2024-01-01T18:35:00Z", "Asia/Kolkata").isoDay == 2, "local date can differ from UTC");
        check(tuesday.sameMinute(at("2024-01-02T00:00:39Z", "UTC")), "within-minute update not needed");
        check(!tuesday.sameMinute(at("2024-01-09T00:00:00Z", "UTC")), "same weekday next week is stale");
        check(!tuesday.sameMinute(at("2024-01-01T18:30:00Z", "Asia/Kolkata")), "timezone change invalidates matching local minute");
        check(!tuesday.sameMinute(null) && LocalCivilClock.read(null) == null, "unknown clock is not today");
        check(monday.epochDay!=null && tuesday.epochDay!=null && monday.epochDay+1==tuesday.epochDay,"local midnight changes civil date");
        check(at("2024-01-01T18:35:00Z","Asia/Kolkata").epochDay.equals(tuesday.epochDay),"Indian midnight does not use UTC day");
        LocalCivilClock beforeDst=at("2024-03-10T06:59:59Z","America/New_York"),afterDst=at("2024-03-10T07:01:00Z","America/New_York");
        check(beforeDst.epochDay.equals(afterDst.epochDay) && afterDst.minuteOfDay-beforeDst.minuteOfDay==62,"DST skipped hour is not a new day");
        System.out.println("LocalCivilClockTest: " + assertions + " checks passed");
    }
}
