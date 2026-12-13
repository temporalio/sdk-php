<?php

declare(strict_types=1);

namespace DataConverter;

use Temporal\Api\Common\V1\Payloads;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\Type;
use Temporal\Workflow\ReturnType;

#[\Testo\Filter\Group('unit', 'protocol')]
final class EncodedValuesTestCase
{
    public static function getNotNullableTypes(): iterable
    {
        yield [Type::create(Type::TYPE_ARRAY)];
        yield [Type::create(Type::TYPE_OBJECT)];
        yield [Type::create(Type::TYPE_STRING)];
        yield [Type::create(Type::TYPE_BOOL)];
        yield [Type::create(Type::TYPE_INT)];
        yield [Type::create(Type::TYPE_FLOAT)];
        yield [Type::create(Type::TYPE_TRUE)];
        yield [Type::create(Type::TYPE_FALSE)];
        yield [Type::create(self::class)];
        yield [Type::TYPE_ARRAY];
        yield [Type::TYPE_OBJECT];
        yield [Type::TYPE_STRING];
        yield [Type::TYPE_BOOL];
        yield [Type::TYPE_INT];
        yield [Type::TYPE_FLOAT];
        yield [Type::TYPE_TRUE];
        yield [Type::TYPE_FALSE];
        yield [self::class];
        yield [new ReturnType(self::class)];
        yield [self::getReturnType(static fn(): string => '')];
        yield [self::getReturnType(static fn(): int => 0)];
        yield [self::getReturnType(static fn(): float => 0.0)];
        yield [self::getReturnType(static fn(): bool => false)];
        yield [self::getReturnType(static fn(): array => [])];
        yield [self::getReturnType(static fn(): object => new \stdClass())];
        yield 'union' => [[self::getReturnType(static fn(): int|string => 0)]];
    }

    public static function getNullableTypes(): iterable
    {
        yield [null];
        yield [Type::create(Type::TYPE_ANY)];
        yield [Type::create(Type::TYPE_VOID)];
        yield [Type::create(Type::TYPE_NULL)];
        yield [new Type(self::class, true)];
        yield [new ReturnType(self::class, true)];
        yield [Type::TYPE_ANY];
        yield [Type::TYPE_VOID];
        yield [Type::TYPE_NULL];
        yield 'nullable' => [self::getReturnType(static fn(): ?string => null)];
        yield 'mixed' => [self::getReturnType(static fn(): mixed => null)];
        yield 'void' => [self::getReturnType(static function (): void {})];
        yield 'union' => [self::getReturnType(static fn(): int|string|null => null)];
    }

    #[\Testo\Test]
    public function nullValuesAreReturned(): void
    {
        $encodedValues = EncodedValues::fromValues([null, 'something'], new DataConverter());
        \Testo\Assert::null($encodedValues->getValue(0));
    }

    #[\Testo\Test]
    #[\Testo\Data\DataProvider('getNullableTypes')]
    public function payloadWithoutValueDecoding(mixed $type): void
    {
        $encodedValues = EncodedValues::fromPayloadCollection(new \ArrayIterator([]));

        \Testo\Assert::null($encodedValues->getValue(0, $type));
    }

    #[\Testo\Test]
    #[\Testo\Data\DataProvider('getNotNullableTypes')]
    public function payloadWithoutValueDecodingNotNullable(mixed $type): void
    {
        $encodedValues = EncodedValues::fromPayloadCollection(new \ArrayIterator([
            new Payloads(),
        ]));

        \Testo\Expect::exception(\LogicException::class)->withMessageContaining('DataConverter is not set');

        $encodedValues->getValue(0, $type);
    }

    #[\Testo\Test]
    public function testEmpty(): void
    {
        $ev = EncodedValues::empty();

        \Testo\Assert::instanceOf($ev, EncodedValues::class);
        \Testo\Assert::blank($ev->getValues());
        \Testo\Assert::null($ev->getValue(0));
    }

    #[\Testo\Test]
    public function testGetValuesFromEmptyPayloads(): void
    {
        $dataConverter = new DataConverter();
        $ev = EncodedValues::fromPayloads(new Payloads(), $dataConverter);

        \Testo\Assert::instanceOf($ev, EncodedValues::class);
        \Testo\Assert::blank($ev->getValues());
        \Testo\Assert::null($ev->getValue(0));
    }

    #[\Testo\Test]
    public function testGetValueFromEmptyValues(): void
    {
        $ev = EncodedValues::fromValues([]);

        \Testo\Assert::instanceOf($ev, EncodedValues::class);
        \Testo\Assert::blank($ev->getValues());
        \Testo\Assert::null($ev->getValue(0));
    }

    #[\Testo\Test]
    public function testOutOfBounds(): void
    {
        $ev = EncodedValues::fromValues([]);

        \Testo\Expect::exception(\OutOfBoundsException::class)->withMessageContaining('Index 1 is out of bounds.');

        $ev->getValue(1);
    }

    private static function getReturnType(\Closure $closure): \ReflectionType
    {
        return (new \ReflectionFunction($closure))->getReturnType();
    }
}
