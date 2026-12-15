<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter;

use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\DataConverter\DataConverter;
use Temporal\Tests\Unit\AbstractUnit;

final class DateTimeDecodingTestCase extends AbstractUnit
{
    public static function dateClasses(): iterable
    {
        yield 'DateTime' => [\DateTime::class, \DateTime::class];
        yield 'DateTimeImmutable' => [\DateTimeImmutable::class, \DateTimeImmutable::class];
        yield 'DateTimeInterface' => [\DateTimeInterface::class, \DateTimeImmutable::class];
    }

    #[DataProvider('dateClasses')]
    public function testDateRoundTrip(string $type, string $expectedClass): void
    {
        $converter = DataConverter::createDefault();
        $value = new \DateTime('2026-01-01T01:02:03+04:00');

        $decoded = $converter->fromPayload($converter->toPayload($value), $type);

        $this->assertSame($expectedClass, $decoded::class);
        $this->assertSame('2026-01-01T01:02:03+04:00', $decoded->format(\DateTimeInterface::RFC3339));
    }
}
