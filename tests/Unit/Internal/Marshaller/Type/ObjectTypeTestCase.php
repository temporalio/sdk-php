<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Internal\Marshaller\Type\ObjectType;

#[\Testo\Codecov\Covers(ObjectType::class)]
final class ObjectTypeTestCase
{
    #[\Testo\Test]
    public function testMatchBuiltinObject(): void
    {
        $type = $this->createReflectionNamedType('object', true);
        \Testo\Assert::true(ObjectType::match($type));
    }

    #[\Testo\Test]
    public function testMatchNonBuiltinClass(): void
    {
        $type = $this->createReflectionNamedType(\stdClass::class, false);
        \Testo\Assert::true(ObjectType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForBuiltinNonObject(): void
    {
        $type = $this->createReflectionNamedType('string', true);
        \Testo\Assert::false(ObjectType::match($type));
    }

    #[\Testo\Test]
    public function testParseObjectInstanceOf(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ObjectType($marshaller, \stdClass::class);

        $obj = (object) ['foo' => 'bar'];
        $result = $type->parse($obj, null);

        \Testo\Assert::same($result, $obj);
    }

    #[\Testo\Test]
    public function testParseArrayIntoStdClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ObjectType($marshaller, \stdClass::class);

        $result = $type->parse(['foo' => 'bar'], null);

        \Testo\Assert::instanceOf($result, \stdClass::class);
        \Testo\Assert::same($result->foo, 'bar');
    }

    #[\Testo\Test]
    public function testParseArrayIntoStdClassWithCurrent(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ObjectType($marshaller, \stdClass::class);

        $current = (object) ['existing' => 'value'];
        $result = $type->parse(['foo' => 'bar'], $current);

        \Testo\Assert::same($result->foo, 'bar');
    }

    #[\Testo\Test]
    public function testParseArrayIntoTypedObjectUsesMarshaller(): void
    {
        $target = new class {
            public string $foo = '';
        };
        $targetClass = $target::class;

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('unmarshal')->times(1)->with(['foo' => 'bar'], \JMac\Testing\Matching\Argument::type($targetClass), \JMac\Testing\Matching\Argument::remaining())->resolves(function (array $data, object $obj) {
            $obj->foo = $data['foo'];
            return $obj;
        });

        $type = new ObjectType($marshaller, $targetClass);
        $result = $type->parse(['foo' => 'bar'], null);

        \Testo\Assert::same($result->foo, 'bar');
    }

    #[\Testo\Test]
    public function testParseNullIntoTypedObject(): void
    {
        $target = new class {
            public string $foo = 'default';
        };
        $targetClass = $target::class;

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('unmarshal')->times(1)->resolves(fn(...$args) => $args[1]);

        $type = new ObjectType($marshaller, $targetClass);
        $result = $type->parse(null, null);

        \Testo\Assert::instanceOf($result, $targetClass);
    }

    #[\Testo\Test]
    public function testSerializeStdClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ObjectType($marshaller, \stdClass::class);

        $result = $type->serialize((object) ['a' => 1, 'b' => 2]);

        \Testo\Assert::same($result, ['a' => 1, 'b' => 2]);
    }

    #[\Testo\Test]
    public function testSerializeTypedObjectUsesMarshaller(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('marshal')->times(1)->returns(['foo' => 'bar']);

        $target = new class {
            public string $foo = 'bar';
        };
        $type = new ObjectType($marshaller, $target::class);

        $result = $type->serialize($target);

        \Testo\Assert::same($result, ['foo' => 'bar']);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForBuiltinType(): void
    {
        $property = $this->createPropertyWithType('string', true, false);
        \Testo\Assert::null(ObjectType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleForNonNullableObject(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, false);

        $rule = ObjectType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, ObjectType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForNullableObject(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, true);

        $rule = ObjectType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, NullableType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonReflectionNamedType(): void
    {
        $property = new ReflectionPropertyFake(null);

        \Testo\Assert::null(ObjectType::makeRule($property));
    }

    #[\Testo\Test]
    public function testDefaultClassIsStdClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ObjectType($marshaller);

        $result = $type->parse(['x' => 1], null);

        \Testo\Assert::instanceOf($result, \stdClass::class);
        \Testo\Assert::same($result->x, 1);
    }

    #[\Testo\Test]
    public function testParseWithExistingTypedObject(): void
    {
        $target = new class {
            public string $foo = '';
        };

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('unmarshal')->times(1)->resolves(function (array $data, object $obj) {
            $obj->foo = $data['foo'];
            return $obj;
        });

        $type = new ObjectType($marshaller, $target::class);
        $existing = clone $target;
        $result = $type->parse(['foo' => 'updated'], $existing);

        \Testo\Assert::same($result->foo, 'updated');
    }

    #[\Testo\Test]
    public function testDeprecatedInstanceMethodWithStdClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ObjectType($marshaller, \stdClass::class);

        $method = new \ReflectionMethod($type, 'instance');
        $result = $method->invoke($type, ['a' => 1, 'b' => 2]);

        \Testo\Assert::instanceOf($result, \stdClass::class);
        \Testo\Assert::same($result->a, 1);
        \Testo\Assert::same($result->b, 2);
    }

    #[\Testo\Test]
    public function testDeprecatedInstanceMethodWithTypedClass(): void
    {
        $target = new class {
            public string $foo = '';
        };
        $targetClass = $target::class;

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('unmarshal')->times(1)->resolves(function (array $data, object $obj) {
            $obj->foo = $data['foo'];
            return $obj;
        });

        $type = new ObjectType($marshaller, $targetClass);

        $method = new \ReflectionMethod($type, 'instance');
        $result = $method->invoke($type, ['foo' => 'bar']);

        \Testo\Assert::instanceOf($result, $targetClass);
        \Testo\Assert::same($result->foo, 'bar');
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
