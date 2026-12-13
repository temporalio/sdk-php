<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\OneOfType;

#[\Testo\Codecov\Covers(OneOfType::class)]
final class OneOfTypeTestCase
{
    #[\Testo\Test]
    public function testParseObjectInstanceOfParentClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, \stdClass::class, ['field' => \stdClass::class]);

        $obj = (object) ['foo' => 'bar'];
        $result = $type->parse($obj, null);

        \Testo\Assert::same($result, $obj);
    }

    #[\Testo\Test]
    public function testParseNonArrayThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, \stdClass::class, ['field' => \stdClass::class]);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('must be a type of array');

        $type->parse('string', null);
    }

    #[\Testo\Test]
    public function testParseNullableWithNoCaseDetected(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, \stdClass::class, ['field' => \stdClass::class], nullable: true);

        $result = $type->parse(['unknown' => 'data'], null);

        \Testo\Assert::null($result);
    }

    #[\Testo\Test]
    public function testParseNonNullableWithNoCaseDetectedThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, \stdClass::class, ['field' => \stdClass::class], nullable: false);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Unable to detect OneOf case');

        $type->parse(['unknown' => 'data'], null);
    }

    #[\Testo\Test]
    public function testParseNonNullableWithNoCaseShowsParentClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, \stdClass::class, ['field' => \stdClass::class], nullable: false);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('`stdClass`');

        $type->parse(['unknown' => 'data'], null);
    }

    #[\Testo\Test]
    public function testParseNonNullableWithoutParentClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, null, ['field' => \stdClass::class], nullable: false);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Unable to detect OneOf case for non-nullable type.');

        $type->parse(['unknown' => 'data'], null);
    }

    #[\Testo\Test]
    public function testParseDetectedCaseUsesMarshaller(): void
    {
        $target = new class {
            public string $name = '';
        };
        $targetClass = $target::class;

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('unmarshal')->times(1)->resolves(function (array $data, object $obj) {
            $obj->name = $data['name'];
            return $obj;
        });

        $type = new OneOfType($marshaller, null, ['typeA' => $targetClass]);

        $result = $type->parse(['typeA' => ['name' => 'test']], null);

        \Testo\Assert::instanceOf($result, $targetClass);
        \Testo\Assert::same($result->name, 'test');
    }

    #[\Testo\Test]
    public function testParseDetectedCaseWithExistingCurrentOfSameClass(): void
    {
        $target = new class {
            public string $name = '';
        };
        $targetClass = $target::class;

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('unmarshal')->times(1)->resolves(function (array $data, object $obj) {
            $obj->name = $data['name'];
            return $obj;
        });

        $type = new OneOfType($marshaller, null, ['typeA' => $targetClass]);

        $existing = clone $target;
        $result = $type->parse(['typeA' => ['name' => 'updated']], $existing);

        \Testo\Assert::same($result, $existing);
        \Testo\Assert::same($result->name, 'updated');
    }

    #[\Testo\Test]
    public function testParseStdClassCase(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, null, ['typeA' => \stdClass::class]);

        $current = new \stdClass();
        $result = $type->parse(['typeA' => ['foo' => 'bar']], $current);

        \Testo\Assert::same($result, $current);
        \Testo\Assert::same($result->foo, 'bar');
    }

    #[\Testo\Test]
    public function testSerializeNullableNull(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, null, ['typeA' => \stdClass::class], nullable: true);

        $result = $type->serialize(null);

        \Testo\Assert::same($result, []);
    }

    #[\Testo\Test]
    public function testSerializeNonObjectThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, null, ['typeA' => \stdClass::class], nullable: false);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('must be a type of object');

        $type->serialize('string');
    }

    #[\Testo\Test]
    public function testSerializeMatchingCase(): void
    {
        $target = new class {
            public string $foo = 'bar';
        };
        $targetClass = $target::class;

        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->expects('marshal')->times(1)->with($target, \JMac\Testing\Matching\Argument::remaining())->returns(['foo' => 'bar']);

        $type = new OneOfType($marshaller, null, ['typeA' => $targetClass]);

        $result = $type->serialize($target);

        \Testo\Assert::same($result, ['typeA' => ['foo' => 'bar']]);
    }

    #[\Testo\Test]
    public function testSerializeNoMatchingCaseThrowsTypeError(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new OneOfType($marshaller, null, ['typeA' => \stdClass::class]);

        $unregistered = new class {};

        // serialize method doesn't return when no case matches, causing TypeError
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Passed value must be a type of one of the allowed classes, but class@anonymous given.');

        $type->serialize($unregistered);
    }
}
