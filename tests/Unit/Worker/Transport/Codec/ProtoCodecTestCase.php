<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker\Transport\Codec;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;
use RoadRunner\Temporal\DTO\V1\Frame;
use RoadRunner\Temporal\DTO\V1\Message;
use Temporal\DataConverter\DataConverter;
use Temporal\Worker\Transport\Codec\ProtoCodec;
use Temporal\Worker\Transport\Command\ServerResponseInterface;

#[CoversClass(ProtoCodec::class)]
final class ProtoCodecTestCase extends TestCase
{
    private const TIME_FORMAT = 'Y-m-d\TH:i:s.uP e';

    private string $defaultTimeZone;

    public function testMessagesWithEqualTickTimeShareTime(): void
    {
        $times = $this->decodeTimes(['2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', '2026-01-01T00:00:05.5Z']);

        $this->assertSame($times[0], $times[1]);
        $this->assertSame('2026-01-01T09:00:00.000000+09:00 Asia/Tokyo', $times[0]->format(self::TIME_FORMAT));
        $this->assertSame('2026-01-01T09:00:05.500000+09:00 Asia/Tokyo', $times[2]->format(self::TIME_FORMAT));
    }

    public function testHeaderTickTimeOverridesMessageTickTime(): void
    {
        $times = $this->decodeTimes(['2026-01-01T00:00:00Z', '2026-01-01T00:00:05Z'], [
            'tickTime' => '2026-02-01T00:00:00.25Z',
        ]);

        $this->assertSame($times[0], $times[1]);
        $this->assertSame('2026-02-01T09:00:00.250000+09:00 Asia/Tokyo', $times[0]->format(self::TIME_FORMAT));
    }

    public function testEmptyTickTimeIsNowForEveryMessage(): void
    {
        $before = new \DateTimeImmutable();
        $times = $this->decodeTimes(['', '']);
        $after = new \DateTimeImmutable();

        $this->assertNotSame($times[0], $times[1]);
        $this->assertSame('Asia/Tokyo', $times[0]->getTimezone()->getName());
        $this->assertGreaterThanOrEqual($before, $times[0]);
        $this->assertGreaterThanOrEqual($times[0], $times[1]);
        $this->assertLessThanOrEqual($after, $times[1]);
    }

    protected function setUp(): void
    {
        $this->defaultTimeZone = \date_default_timezone_get();
        \date_default_timezone_set('Asia/Tokyo');
    }

    protected function tearDown(): void
    {
        \date_default_timezone_set($this->defaultTimeZone);
    }

    /**
     * @param list<string> $tickTimes
     * @param array<string, string> $headers
     * @return list<\DateTimeImmutable>
     */
    private function decodeTimes(array $tickTimes, array $headers = []): array
    {
        $messages = [];
        foreach ($tickTimes as $i => $tickTime) {
            $messages[] = (new Message())->setId($i + 1)->setTickTime($tickTime);
        }

        $times = [];
        $batch = (new Frame())->setMessages($messages)->serializeToString();
        foreach ((new ProtoCodec(DataConverter::createDefault()))->decode($batch, $headers) as $response) {
            \assert($response instanceof ServerResponseInterface);
            $times[] = $response->getTickInfo()->time;
        }

        return $times;
    }
}
