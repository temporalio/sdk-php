<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Api\Common\V1\Header;
use Temporal\Api\Common\V1\Memo;
use Temporal\Api\Common\V1\Payloads;
use Temporal\Api\Common\V1\SearchAttributes;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedCollection;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\EncodedCollectionType;

#[\Testo\Codecov\Covers(EncodedCollectionType::class)]
final class EncodedCollectionTypeTestCase
{
    #[\Testo\Test]
    public function testMatchReturnsTrueForEncodedCollection(): void
    {
        $type = $this->createReflectionNamedType(EncodedCollection::class, false);

        \Testo\Assert::true(EncodedCollectionType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForBuiltinType(): void
    {
        $type = $this->createReflectionNamedType('array', true);

        \Testo\Assert::false(EncodedCollectionType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForUnrelatedClass(): void
    {
        $type = $this->createReflectionNamedType(\stdClass::class, false);

        \Testo\Assert::false(EncodedCollectionType::match($type));
    }

    #[\Testo\Test]
    public function testParseNull(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller);

        $result = $type->parse(null, null);

        \Testo\Assert::instanceOf($result, EncodedCollection::class);
        \Testo\Assert::true($result->isEmpty());
    }

    #[\Testo\Test]
    public function testParseArray(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller);

        $result = $type->parse(['key' => 'value'], null);

        \Testo\Assert::instanceOf($result, EncodedCollection::class);
        \Testo\Assert::same($result->getValue('key'), 'value');
    }

    #[\Testo\Test]
    public function testParseEncodedCollection(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller);

        $collection = EncodedCollection::fromValues(['k' => 'v']);
        $result = $type->parse($collection, null);

        \Testo\Assert::same($result, $collection);
    }

    #[\Testo\Test]
    public function testParseInvalidTypeThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Unsupported value type');

        $type->parse(42, null);
    }

    #[\Testo\Test]
    public function testSerializeWithoutMarshalTo(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller);

        $collection = EncodedCollection::fromValues(['a' => 1, 'b' => 2]);
        $result = $type->serialize($collection);

        \Testo\Assert::same($result, ['a' => 1, 'b' => 2]);
    }

    #[\Testo\Test]
    public function testSerializeNonEncodedCollectionThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Unsupported value type');

        $type->serialize('not a collection');
    }

    #[\Testo\Test]
    public function testSerializeWithUnsupportedMarshalToThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller, \stdClass::class);

        $collection = EncodedCollection::empty();

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Unsupported target type');

        $type->serialize($collection);
    }

    #[\Testo\Test]
    public function testSerializeWithSearchAttributesMarshalTo(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller, SearchAttributes::class);

        $converter = \JMac\Testing\Double::for(DataConverterInterface::class);
        $converter->allows('toPayload')->returns(new \Temporal\Api\Common\V1\Payload());

        $collection = EncodedCollection::fromValues(['key' => 'val'], $converter);
        $result = $type->serialize($collection);

        \Testo\Assert::instanceOf($result, SearchAttributes::class);
    }

    #[\Testo\Test]
    public function testSerializeWithMemoMarshalTo(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller, Memo::class);

        $converter = \JMac\Testing\Double::for(DataConverterInterface::class);
        $converter->allows('toPayload')->returns(new \Temporal\Api\Common\V1\Payload());

        $collection = EncodedCollection::fromValues(['key' => 'val'], $converter);
        $result = $type->serialize($collection);

        \Testo\Assert::instanceOf($result, Memo::class);
    }

    #[\Testo\Test]
    public function testSerializeWithPayloadsMarshalTo(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller, Payloads::class);

        $converter = \JMac\Testing\Double::for(DataConverterInterface::class);
        $converter->allows('toPayload')->returns(new \Temporal\Api\Common\V1\Payload());

        $collection = EncodedCollection::fromValues(['key' => 'val'], $converter);
        $result = $type->serialize($collection);

        \Testo\Assert::instanceOf($result, Payloads::class);
    }

    #[\Testo\Test]
    public function testSerializeWithHeaderMarshalTo(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EncodedCollectionType($marshaller, Header::class);

        $converter = \JMac\Testing\Double::for(DataConverterInterface::class);
        $converter->allows('toPayload')->returns(new \Temporal\Api\Common\V1\Payload());

        $collection = EncodedCollection::fromValues(['key' => 'val'], $converter);
        $result = $type->serialize($collection);

        \Testo\Assert::instanceOf($result, Header::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForBuiltinType(): void
    {
        $property = $this->createPropertyWithType('array', true, false);

        \Testo\Assert::null(EncodedCollectionType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonMatchingClass(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, false);

        \Testo\Assert::null(EncodedCollectionType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsRuleForEncodedCollection(): void
    {
        $property = $this->createPropertyWithType(EncodedCollection::class, false, false);

        $rule = EncodedCollectionType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, EncodedCollectionType::class);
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
