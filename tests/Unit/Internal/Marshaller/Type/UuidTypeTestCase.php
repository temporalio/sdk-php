<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Ramsey\Uuid\Rfc4122\UuidV4;
use Ramsey\Uuid\UuidInterface;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Internal\Marshaller\Type\UuidType;

#[\Testo\Codecov\Covers(UuidType::class)]
final class UuidTypeTestCase
{
    #[\Testo\Test]
    public function testMatchUuidInterface(): void
    {
        $type = $this->createReflectionNamedType(UuidInterface::class, false);
        \Testo\Assert::true(UuidType::match($type));
    }

    #[\Testo\Test]
    public function testMatchUuidV4(): void
    {
        $type = $this->createReflectionNamedType(UuidV4::class, false);
        \Testo\Assert::true(UuidType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForBuiltin(): void
    {
        $type = $this->createReflectionNamedType('string', true);
        \Testo\Assert::false(UuidType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForNonUuid(): void
    {
        $type = $this->createReflectionNamedType(\stdClass::class, false);
        \Testo\Assert::false(UuidType::match($type));
    }

    #[\Testo\Test]
    public function testParse(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new UuidType($marshaller);

        $result = $type->parse('d1fb065d-f118-477d-a62a-ef93dc7ee03f', null);

        \Testo\Assert::instanceOf($result, UuidInterface::class);
        \Testo\Assert::same($result->toString(), 'd1fb065d-f118-477d-a62a-ef93dc7ee03f');
    }

    #[\Testo\Test]
    public function testSerialize(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new UuidType($marshaller);

        $uuid = UuidV4::fromString('d1fb065d-f118-477d-a62a-ef93dc7ee03f');
        $result = $type->serialize($uuid);

        \Testo\Assert::same($result, 'd1fb065d-f118-477d-a62a-ef93dc7ee03f');
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonUuid(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, false);
        \Testo\Assert::null(UuidType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleForNonNullableUuid(): void
    {
        $property = $this->createPropertyWithType(UuidInterface::class, false, false);

        $rule = UuidType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, UuidType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForNullableUuid(): void
    {
        $property = $this->createPropertyWithType(UuidInterface::class, false, true);

        $rule = UuidType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, NullableType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForBuiltin(): void
    {
        $property = $this->createPropertyWithType('string', true, false);
        \Testo\Assert::null(UuidType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonReflectionNamedType(): void
    {
        $property = new ReflectionPropertyFake(null);

        \Testo\Assert::null(UuidType::makeRule($property));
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
