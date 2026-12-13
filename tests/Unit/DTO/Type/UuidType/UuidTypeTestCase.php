<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO\Type\UuidType;

use Ramsey\Uuid\Uuid;
use Ramsey\Uuid\UuidInterface;
use ReflectionClass;
use Temporal\Internal\Marshaller\MarshallingRule;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Internal\Marshaller\Type\UuidType;
use Temporal\Tests\Unit\DTO\AbstractDTOMarshalling;
use Temporal\Tests\Unit\DTO\Type\UuidType\Stub\UuidObjectProp;
use Temporal\Tests\Unit\Internal\Marshaller\Fixture\PropertyType;

final class UuidTypeTestCase extends AbstractDTOMarshalling
{
    #[\Testo\Data\DataProvider('matchDataProvider')]
    #[\Testo\Test]
    public function testMatch(string $property, bool $expected): void
    {
        \Testo\Assert::same($expected, UuidType::match((new \ReflectionProperty(PropertyType::class, $property))->getType()));
    }

    #[\Testo\Data\DataProvider('makeRuleDataProvider')]
    #[\Testo\Test]
    public function testMakeRule(string $property, mixed $expected): void
    {
        \Testo\Assert::equals($expected, UuidType::makeRule(new \ReflectionProperty(PropertyType::class, $property)));
    }

    #[\Testo\Test]
    public function testParse(): void
    {
        $type = new UuidType($this->marshaller);

        \Testo\Assert::equals($type->parse('d1fb065d-f118-477d-a62a-ef93dc7ee03f', null), Uuid::fromString('d1fb065d-f118-477d-a62a-ef93dc7ee03f'));
    }

    #[\Testo\Test]
    public function testSerialize(): void
    {
        $type = new UuidType($this->marshaller);

        \Testo\Assert::equals($type->serialize(Uuid::fromString('d1fb065d-f118-477d-a62a-ef93dc7ee03f')), 'd1fb065d-f118-477d-a62a-ef93dc7ee03f');
    }

    public static function matchDataProvider(): \Traversable
    {
        yield ['string', false];
        yield ['int', false];
        yield ['float', false];
        yield ['bool', false];
        yield ['array', false];
        yield ['nullableString', false];
        yield ['nullableInt', false];
        yield ['nullableFloat', false];
        yield ['nullableBool', false];
        yield ['nullableArray', false];
        yield ['uuid', true];
        yield ['nullableUuid', true];
    }

    public static function makeRuleDataProvider(): \Traversable
    {
        yield ['string', null];
        yield ['int', null];
        yield ['float', null];
        yield ['bool', null];
        yield ['array', null];
        yield ['nullableString', null];
        yield ['nullableInt', null];
        yield ['nullableFloat', null];
        yield ['nullableBool', null];
        yield ['nullableArray', null];
        yield [
            'uuid',
            new MarshallingRule('uuid', UuidType::class, UuidInterface::class)
        ];
        yield [
            'nullableUuid',
            new MarshallingRule(
                'nullableUuid',
                NullableType::class,
                new MarshallingRule(type: UuidType::class, of: UuidInterface::class),
            )
        ];
    }

    #[\Testo\Test]
    public function testMarshalUuidDto(): void
    {
        $string = '5e71ffd6-36e7-4e72-b3a5-f62dc46d35eb';
        $dto = new UuidObjectProp(Uuid::fromString($string));

        $result = $this->marshal($dto);
        \Testo\Assert::same($result, ['interface' => $string]);
    }

    #[\Testo\Test]
    public function testUnmarshalUuidDto(): void
    {
        $string = '5e71ffd6-36e7-4e72-b3a5-f62dc46d35eb';
        $dto = $this->unmarshal([
            'interface' => $string,
        ], (new ReflectionClass(UuidObjectProp::class))->newInstanceWithoutConstructor());

        \Testo\Assert::same($dto->interface->toString(), $string);
    }


    protected function getTypeMatchers(): array
    {
        return [
            UuidType::class,
        ];
    }
}
