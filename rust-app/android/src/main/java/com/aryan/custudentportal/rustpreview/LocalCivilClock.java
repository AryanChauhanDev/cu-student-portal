package com.aryan.custudentportal.rustpreview;

import java.util.Calendar;

/** Platform local presentation time only; never use this clock for a security lease. */
final class LocalCivilClock {
    final int isoDay;
    final int minuteOfDay;
    final long untilMinuteTick;
    final Long epochDay;
    private final int year;
    private final int dateInYear;
    private final int utcOffset;

    private LocalCivilClock(int day, int minute, long tick, int year, int dateInYear, int utcOffset, Long epochDay) {
        this.epochDay = epochDay;
        this.isoDay = day;
        this.minuteOfDay = minute;
        this.untilMinuteTick = tick;
        this.year = year;
        this.dateInYear = dateInYear;
        this.utcOffset = utcOffset;
    }

    static LocalCivilClock now() {
        try {
            return read(Calendar.getInstance()); // Android supplies the phone's current local timezone.
        } catch (RuntimeException unavailable) {
            return null;
        }
    }

    static LocalCivilClock read(Calendar clock) {
        if (clock == null) return null;
        int weekday = clock.get(Calendar.DAY_OF_WEEK);
        int hour = clock.get(Calendar.HOUR_OF_DAY);
        int minute = clock.get(Calendar.MINUTE);
        int second = clock.get(Calendar.SECOND);
        int millis = clock.get(Calendar.MILLISECOND);
        if (weekday < Calendar.SUNDAY || weekday > Calendar.SATURDAY || hour < 0 || hour >= 24
                || minute < 0 || minute >= 60 || second < 0 || second >= 60 || millis < 0 || millis >= 1000) return null;
        int isoDay = (weekday + 5) % 7 + 1;
        // Use this exact local Calendar instant and zone, never UTC or the wall clock a second time.
        Long epochDay=null;
        try {
            java.time.LocalDate date=java.time.Instant.ofEpochMilli(clock.getTimeInMillis())
                .atZone(clock.getTimeZone().toZoneId()).toLocalDate();
            if(date.getDayOfWeek().getValue()==isoDay && date.getYear()>=1 && date.getYear()<=9999)epochDay=date.toEpochDay();
        } catch(RuntimeException unavailable) { /* minute-only presentation remains available */ }
        return new LocalCivilClock(isoDay, hour * 60 + minute, 60_000L - (second * 1000L + millis),
                clock.get(Calendar.YEAR), clock.get(Calendar.DAY_OF_YEAR),
                clock.get(Calendar.ZONE_OFFSET) + clock.get(Calendar.DST_OFFSET), epochDay);
    }

    boolean sameMinute(LocalCivilClock other) {
        return other != null && isoDay == other.isoDay && minuteOfDay == other.minuteOfDay
                && year == other.year && dateInYear == other.dateInYear && utcOffset == other.utcOffset
                && java.util.Objects.equals(epochDay,other.epochDay);
    }
}
