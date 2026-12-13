<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\MarshallingRule;
use Temporal\Internal\Marshaller\Type\ArrayType;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Internal\Marshaller\Type\ObjectType;
use Temporal\Internal\Marshaller\Type\Type;

#[\Testo\Codecov\Covers(Type::class)]
final class TypeTestCase
{
    #[\Testo\Test]
    public function testOfTypeWithNull(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        // NullableType with null argument creates a type with no inner type
        $type = new NullableType($marshaller, null);

        // Parse should just return the value as-is (no inner type)
        \Testo\Assert::same($type->parse('value', null), 'value');
    }

    #[\Testo\Test]
    public function testOfTypeWithTypeInterfaceClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        // ArrayType implements TypeInterface, so ofType should instantiate it directly
        $type = new NullableType($marshaller, ArrayType::class);

        // Non-null value delegates to inner ArrayType
        \Testo\Assert::same($type->parse([1, 2], []), [1, 2]);
    }

    #[\Testo\Test]
    public function testOfTypeWithNonTypeClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->allows('unmarshal')->resolves(fn(array $data, object $obj) => (object) $data);

        // stdClass is not a TypeInterface, so ofType wraps it in ObjectType
        $type = new NullableType($marshaller, \stdClass::class);

        $result = $type->parse(['foo' => 'bar'], null);
        \Testo\Assert::instanceOf($result, \stdClass::class);
        \Testo\Assert::same($result->foo, 'bar');
    }

    #[\Testo\Test]
    public function testOfTypeWithMarshallingRule(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);

        $rule = new MarshallingRule(type: ArrayType::class);
        $type = new NullableType($marshaller, $rule);

        \Testo\Assert::same($type->parse([1, 2], []), [1, 2]);
    }

    #[\Testo\Test]
    public function testOfTypeWithMarshallingRuleNullType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);

        $rule = new MarshallingRule(type: null);
        $type = new NullableType($marshaller, $rule);

        // When rule type is null, ofType returns null, and NullableType has no inner type
        \Testo\Assert::same($type->parse('value', null), 'value');
    }

    #[\Testo\Test]
    public function testOfTypeWithMarshallingRuleAndArgs(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->allows('unmarshal')->resolves(fn(array $data, object $obj) => (object) $data);

        // MarshallingRule with of= argument passes it as constructor arg to the type
        $rule = new MarshallingRule(type: ObjectType::class, of: \stdClass::class);
        $type = new NullableType($marshaller, $rule);

        $result = $type->parse(['x' => 1], null);
        \Testo\Assert::instanceOf($result, \stdClass::class);
    }
}
