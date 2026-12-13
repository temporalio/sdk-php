<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller;

use Ramsey\Uuid\Rfc4122\UuidV4;
use Spiral\Attributes\AttributeReader;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Tests\Unit\Internal\Marshaller\Fixture\A;
use Temporal\Tests\Unit\Internal\Marshaller\Fixture\B;
use Temporal\Tests\Unit\Internal\Marshaller\Fixture\MultiMarshal;
use Temporal\Tests\Unit\Internal\Marshaller\Fixture\Uuid;

/**
 * @internal
 */
#[\Testo\Codecov\Covers(\Temporal\Internal\Marshaller\Marshaller::class)]
final class MarshallerTestCase
{
    #[\Testo\Test]
    public function testNestedNullableObjectWasSerialized(): void
    {
        $marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));
        \Testo\Assert::equals($marshaller->marshal(new A('x')), ['x' => 'x', 'b' => null]);
    }

    #[\Testo\Test]
    public function testNestedNotNullableObjectWasSerialized(): void
    {
        $marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));
        \Testo\Assert::equals($marshaller->marshal(new A('x', new B('y'))), ['x' => 'x', 'b' => ['code' => 'y', 'description' => null]]);
    }

    #[\Testo\Test]
    public function testMarshalUuid(): void
    {
        $marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));

        \Testo\Assert::same($marshaller->marshal(new Uuid(UuidV4::fromString('d1fb065d-f118-477d-a62a-ef93dc7ee03f'))), ['uuid' => 'd1fb065d-f118-477d-a62a-ef93dc7ee03f', 'nullableUuid' => null]);

        \Testo\Assert::same($marshaller->marshal(new Uuid(
            UuidV4::fromString('d1fb065d-f118-477d-a62a-ef93dc7ee03f'),
            UuidV4::fromString('c4cf52f6-32ba-428c-ae7d-25aaa4057f5b'),
        )), [
            'uuid' => 'd1fb065d-f118-477d-a62a-ef93dc7ee03f',
            'nullableUuid' => 'c4cf52f6-32ba-428c-ae7d-25aaa4057f5b'
        ]);
    }

    #[\Testo\Test]
    public function testUnmarshalUuid(): void
    {
        $marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));

        $ref = new \ReflectionClass(Uuid::class);

        \Testo\Assert::equals($marshaller->unmarshal(
            ['uuid' => 'd1fb065d-f118-477d-a62a-ef93dc7ee03f', 'nullableUuid' => null],
            $ref->newInstanceWithoutConstructor()
        ), new Uuid(UuidV4::fromString('d1fb065d-f118-477d-a62a-ef93dc7ee03f'), null));

        \Testo\Assert::equals($marshaller->unmarshal(
            [
                'uuid' => 'd1fb065d-f118-477d-a62a-ef93dc7ee03f',
                'nullableUuid' => 'c4cf52f6-32ba-428c-ae7d-25aaa4057f5b'
            ],
            $ref->newInstanceWithoutConstructor()
        ), new Uuid(
            UuidV4::fromString('d1fb065d-f118-477d-a62a-ef93dc7ee03f'),
            UuidV4::fromString('c4cf52f6-32ba-428c-ae7d-25aaa4057f5b'),
        ));
    }

    #[\Testo\Test]
    public function testUnmarshalMultipleMarshalAttributes(): void
    {
        $marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));

        $obj = new MultiMarshal();

        \Testo\Assert::same($marshaller->unmarshal(['foo-a' => 'foo'], $obj)->foo, 'foo');

        \Testo\Assert::same($marshaller->unmarshal(['foo-b' => 'foo'], $obj)->foo, 'foo');

        \Testo\Assert::same($marshaller->unmarshal(['foo-a' => 'bar', 'foo-b' => 'foo'], $obj)->foo, 'bar');
        \Testo\Assert::same($marshaller->unmarshal(['foo-b' => 'foo', 'foo-a' => 'bar'], $obj)->foo, 'bar');
    }

    #[\Testo\Test]
    public function testMarshalMultipleMarshalAttributes(): void
    {
        $marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));

        $obj = new MultiMarshal();
        $obj->foo = 'bar';

        \Testo\Assert::same($marshaller->marshal($obj), ['foo-a' => 'bar']);
    }
}
