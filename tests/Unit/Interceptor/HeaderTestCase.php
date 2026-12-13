<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\Interceptor;

use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Interceptor\Header;
use Temporal\Tests\Unit\AbstractUnit;

#[\Testo\Filter\Group('unit', 'interceptor')]
class HeaderTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testToHeaderFromValuesWithoutConverterException(): void
    {
        $header = Header::empty()->withValue('foo', 'bar');
        \assert($header instanceof Header);

        \Testo\Assert::count($header, 1);
        \Testo\Assert::same($header->getValue('foo'), 'bar');

        \Testo\Expect::exception(\LogicException::class);
        $header->toHeader();
    }

    #[\Testo\Test]
    public function testToHeaderFromValuesWithConverter(): void
    {
        $converter = $this->getDataConverter();
        $header = Header::empty()->withValue('foo', 'bar');
        \assert($header instanceof Header);
        $header->setDataConverter($converter);

        \Testo\Assert::count($header, 1);
        \Testo\Assert::same($header->getValue('foo'), 'bar');

        $header->toHeader();
        $collection = $header->toHeader()->getFields();
        \Testo\Assert::count($collection, 1);
        \Testo\Assert::same($converter->fromPayload($collection->offsetGet('foo'), null), 'bar');
    }

    #[\Testo\Test]
    public function testWithValueImmutability(): void
    {
        $source = Header::empty();

        $collection = $source->withValue('foo', 'bar');

        \Testo\Assert::count($collection, 1);
        \Testo\Assert::same($collection->getValue('foo'), 'bar');
        // Immutability
        \Testo\Assert::notSame($source, $collection);
    }

    #[\Testo\Data\DataProvider('fromValuesProvider')]
    #[\Testo\Test]
    public function testFromValues(array $input, array $output): void
    {
        $collection = Header::fromValues($input);

        \Testo\Assert::same($collection->getValues(), $output);
    }

    #[\Testo\Test]
    public function testOverwriteProtoWithValue(): void
    {
        $header = Header::fromValues(['foo' => 'bar']);
        \assert($header instanceof Header);
        $header->setDataConverter($this->getDataConverter());
        $protoCollection = $header->toHeader()->getFields();

        $header = Header::fromPayloadCollection($protoCollection, $this->getDataConverter());

        // Check
        \Testo\Assert::same($header->getValue('foo'), 'bar');

        // Overwrite `foo` value
        \Testo\Assert::count($header, 1);
        $header = $header->withValue('foo', 'baz');

        \Testo\Assert::count($header, 1);
        \Testo\Assert::same($header->getValue('foo'), 'baz');
    }

    #[\Testo\Test]
    public function testProtoWithValue(): void
    {
        $header = Header::fromValues(['foo' => 'bar']);
        \assert($header instanceof Header);
        $header->setDataConverter($this->getDataConverter());
        $protoCollection = $header->toHeader()->getFields();

        $header = Header::fromPayloadCollection($protoCollection, $this->getDataConverter())
            ->withValue('baz', 'qux');

        // Overwrite `foo` value
        \Testo\Assert::count($header, 2);
        \Testo\Assert::same($header->getValue('foo'), 'bar');
        \Testo\Assert::same($header->getValue('baz'), 'qux');
    }

    #[\Testo\Test]
    public function testEmptyHeaderToProtoPackable(): void
    {
        $collection = Header::empty();
        \assert($collection instanceof Header);

        $header = $collection->toHeader();
        $header->serializeToString();
        // There is no exception
        \Testo\Assert::true(true);
    }

    #[\Testo\Test]
    public function testHeaderFromValuesToProtoPackable(): void
    {
        $converter = $this->getDataConverter();
        $header = Header::fromValues(['foo' => 'bar']);
        \assert($header instanceof Header);
        $header->setDataConverter($converter);

        $collection = $header->toHeader()->getFields();
        \Testo\Assert::count($collection, 1);
        \Testo\Assert::same($converter->fromPayload($collection->offsetGet('foo'), null), 'bar');
    }

    public static function fromValuesProvider(): iterable
    {
        yield [
            ['foo' => 'bar', 'bar' => 'baz', 'baz' => 'foo'],
            ['foo' => 'bar', 'bar' => 'baz', 'baz' => 'foo'],
        ];

        yield [
            [1 => 'bar', 2 => 4, 3 => 0.5],
            [1 => 'bar', 2 => 4, 3 => 0.5],
        ];

        yield [
            ['foo' => null, 'bar' => $x = new class implements \Stringable {
                public function __toString(): string
                {
                    return 'baz';
                }
            }, 'baz' => false],
            ['foo' => null, 'bar' => $x, 'baz' => false],
        ];
    }

    private function getDataConverter(): DataConverterInterface
    {
        return DataConverter::createDefault();
    }
}
