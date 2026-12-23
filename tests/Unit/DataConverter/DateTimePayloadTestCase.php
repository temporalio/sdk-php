<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter;

use PHPUnit\Framework\TestCase;
use Temporal\Common\SearchAttributes\SearchAttributeKey;
use Temporal\DataConverter\JsonConverter;
use Temporal\DataConverter\Type;
use Temporal\Internal\Marshaller\Meta\MarshalDateTime;
use Temporal\Internal\Transport\Request\UpsertTypedSearchAttributes;

final class DateTimePayloadTestCase extends TestCase
{
    public function testDateTimeFractionalSeconds(): void
    {
        $converter = new JsonConverter();
        $date = new \DateTimeImmutable('2026-01-01T01:02:03.456789Z');
        $payload = $converter->toPayload($date);
        $result = $converter->fromPayload($payload, Type::create(\DateTimeImmutable::class));

        self::assertSame('2026-01-01T01:02:03.456789+00:00', $result->format('Y-m-d\TH:i:s.uP'));
    }

    public function testDateTimeFieldFractionalSeconds(): void
    {
        $converter = new JsonConverter();
        $dto = new class {
            public \DateTimeImmutable $date;
        };
        $dto->date = new \DateTimeImmutable('2026-01-01T01:02:03.456789Z');
        $payload = $converter->toPayload($dto);
        $result = $converter->fromPayload($payload, Type::create($dto::class));

        self::assertSame('2026-01-01T01:02:03.456789+00:00', $result->date->format('Y-m-d\TH:i:s.uP'));
    }

    public function testMarshalDateTimeFieldFractionalSeconds(): void
    {
        $converter = new JsonConverter();
        $dto = new class {
            #[MarshalDateTime(of: \DateTimeImmutable::class)]
            public \DateTimeImmutable $date;
        };
        $dto->date = new \DateTimeImmutable('2026-01-01T01:02:03.456789Z');
        $payload = $converter->toPayload($dto);
        $result = $converter->fromPayload($payload, Type::create($dto::class));

        self::assertSame('2026-01-01T01:02:03.456789+00:00', $result->date->format('Y-m-d\TH:i:s.uP'));
    }

    public function testTypedSearchAttributeFractionalSeconds(): void
    {
        $request = new UpsertTypedSearchAttributes([
            SearchAttributeKey::forDatetime('date')->valueSet(new \DateTimeImmutable('2026-01-01T01:02:03.456789Z')),
        ]);

        self::assertSame(
            '2026-01-01T01:02:03.456789+00:00',
            $request->getOptions()['search_attributes']->date['value'],
        );
    }
}
