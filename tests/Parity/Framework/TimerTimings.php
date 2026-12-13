<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\Framework;

final readonly class TimerTimings
{
    private const STARTED = 'EVENT_TYPE_TIMER_STARTED';
    private const FIRED = 'EVENT_TYPE_TIMER_FIRED';

    public function __construct(
        public float $duration,
        public float $elapsed,
    ) {}

    public static function fromHistory(EventHistory $history): array
    {
        $started = [];
        $timings = [];
        foreach ($history->events as $event) {
            if ($event['eventType'] === self::STARTED) {
                $started[$event['eventId']] = $event;
            }
            if ($event['eventType'] === self::FIRED) {
                $start = $started[$event['timerFiredEventAttributes']['startedEventId']];
                $timings[] = new self(
                    (float) \rtrim($start['timerStartedEventAttributes']['startToFireTimeout'], 's'),
                    self::seconds($event['eventTime']) - self::seconds($start['eventTime']),
                );
            }
        }

        return $timings;
    }

    private static function seconds(string $eventTime): float
    {
        \preg_match('/^(.+T\d\d:\d\d:\d\d)(?:\.(\d+))?Z$/', $eventTime, $parts);

        return (float) (new \DateTimeImmutable($parts[1] . 'Z'))->format('U') + (float) ('0.' . ($parts[2] ?? '0'));
    }
}
