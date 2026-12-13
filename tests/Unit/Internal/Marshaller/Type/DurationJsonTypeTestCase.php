<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Carbon\CarbonInterval;
use Google\Protobuf\Duration;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\DurationJsonType;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Internal\Support\DateInterval;

#[\Testo\Codecov\Covers(DurationJsonType::class)]
final class DurationJsonTypeTestCase
{
    #[\Testo\Test]
    public function testMatchDateInterval(): void
    {
        $type = $this->createReflectionNamedType(\DateInterval::class, false);
        \Testo\Assert::true(DurationJsonType::match($type));
    }

    #[\Testo\Test]
    public function testMatchCarbonInterval(): void
    {
        $type = $this->createReflectionNamedType(CarbonInterval::class, false);
        \Testo\Assert::true(DurationJsonType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForBuiltin(): void
    {
        $type = $this->createReflectionNamedType('int', true);
        \Testo\Assert::false(DurationJsonType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForNonDateInterval(): void
    {
        $type = $this->createReflectionNamedType(\stdClass::class, false);
        \Testo\Assert::false(DurationJsonType::match($type));
    }

    #[\Testo\Test]
    public function testSerializeDateInterval(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DurationJsonType($marshaller);

        $interval = CarbonInterval::seconds(5)->microseconds(500000);
        $result = $type->serialize($interval);

        \Testo\Assert::array($result);
        \Testo\Assert::array($result)->hasKeys('seconds')->hasKeys('nanos');
    }

    #[\Testo\Test]
    public function testSerializeInt(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DurationJsonType($marshaller);

        $result = $type->serialize(30);

        \Testo\Assert::array($result);
        \Testo\Assert::same($result['seconds'], 30);
        \Testo\Assert::same($result['nanos'], 0);
    }

    #[\Testo\Test]
    public function testSerializeString(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DurationJsonType($marshaller);

        $result = $type->serialize('60');

        \Testo\Assert::array($result);
        \Testo\Assert::same($result['seconds'], 60);
    }

    #[\Testo\Test]
    public function testSerializeFloat(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DurationJsonType($marshaller);

        $result = $type->serialize(10.5);

        \Testo\Assert::array($result);
        \Testo\Assert::same($result['seconds'], 10);
        \Testo\Assert::same($result['nanos'], 500000000);
    }

    public static function provideFloatSeconds(): iterable
    {
        yield 'binary fraction below the decimal value' => [8.2, 8, 200_000_000];
        yield 'fraction of nanoseconds' => [1.0000005, 1, 500];
        yield 'rounds up to the next second' => [1.9999999999, 2, 0];
        yield 'negative' => [-1.5, -1, -500_000_000];
        yield 'more seconds than nanoseconds fit in an integer' => [10_000_000_000.5, 10_000_000_000, 500_000_000];
    }

    #[\Testo\Data\DataProvider('provideFloatSeconds')]
    #[\Testo\Test]
    public function testSerializeFloatKeepsNanoseconds(float $value, int $seconds, int $nanos): void
    {
        $type = new DurationJsonType(\JMac\Testing\Double::for(MarshallerInterface::class));

        \Testo\Assert::same($type->serialize($value), ['seconds' => $seconds, 'nanos' => $nanos]);
    }

    #[\Testo\Test]
    public function testSerializeInvalidTypeThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DurationJsonType($marshaller);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid value type');

        $type->serialize(null);
    }

    #[\Testo\Test]
    public function testParseArrayWithSecondsAndNanos(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DurationJsonType($marshaller);

        $result = $type->parse(['seconds' => 5, 'nanos' => 500000000], null);

        \Testo\Assert::instanceOf($result, CarbonInterval::class);
    }

    #[\Testo\Test]
    public function testParseNull(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DurationJsonType($marshaller);

        $result = $type->parse(null, null);

        \Testo\Assert::instanceOf($result, CarbonInterval::class);
    }

    #[\Testo\Test]
    public function testParseFallbackFormat(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DurationJsonType($marshaller, DateInterval::FORMAT_SECONDS);

        $result = $type->parse(60, null);

        \Testo\Assert::instanceOf($result, CarbonInterval::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForBuiltinType(): void
    {
        $property = $this->createPropertyWithType('int', true, false);
        \Testo\Assert::null(DurationJsonType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonDateInterval(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, false);
        \Testo\Assert::null(DurationJsonType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleForNonNullable(): void
    {
        $property = $this->createPropertyWithType(\DateInterval::class, false, false);

        $rule = DurationJsonType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, DurationJsonType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForNullable(): void
    {
        $property = $this->createPropertyWithType(\DateInterval::class, false, true);

        $rule = DurationJsonType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, NullableType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonReflectionNamedType(): void
    {
        $property = new ReflectionPropertyFake(null);

        \Testo\Assert::null(DurationJsonType::makeRule($property));
    }

    private function createReflectionNamedType(string $name, bool $isBuiltin): \ReflectionNamedType
    {
        $type = \JMac\Testing\Double::for(\ReflectionNamedType::class);
        $type->allows('getName')->returns($name);
        $type->allows('isBuiltin')->returns($isBuiltin);
        return $type;
    }

    private function createPropertyWithType(string $typeName, bool $isBuiltin, bool $allowsNull): \ReflectionProperty
    {
        $type = \JMac\Testing\Double::for(\ReflectionNamedType::class);
        $type->allows('getName')->returns($typeName);
        $type->allows('isBuiltin')->returns($isBuiltin);
        $type->allows('allowsNull')->returns($allowsNull);

        $property = new ReflectionPropertyFake($type);

        return $property;
    }
}
