<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO\Type\ArrayType;

use Temporal\Internal\Marshaller\Type\ArrayType;
use Temporal\Tests\Unit\DTO\AbstractDTOMarshalling;

class ArrayTestCase extends AbstractDTOMarshalling
{
    #[\Testo\Test]
    public function testMarshalling(): void
    {
        $dto = new ArrayDto();
        $dto->foo = ['foo'];
        $dto->bar = ['bar'];
        $dto->baz = null;
        $dto->autoArray = ['foo'];
        $dto->nullableFoo = ['bar'];
        $dto->nullableBar = null;
        $dto->iterable = (static function (): \Generator {
            yield 'foo';
        })();
        $dto->iterableNullable = null;
        $dto->assoc = ['foo' => 'bar'];
        $dto->assocOfType = ['foo' => (object)['baz' => 'bar']];

        $result = $this->marshal($dto);
        \Testo\Assert::same($result, [
            'foo' => ['foo'],
            'bar' => ['bar'],
            'baz' => null,
            'autoArray' => ['foo'],
            'nullableFoo' => ['bar'],
            'nullableBar' => null,
            'iterable' => ['foo'],
            'iterableNullable' => null,
            'assoc' => ['foo' => 'bar'],
            'assocOfType' => ['foo' => ['baz' => 'bar']],
        ]);
    }

    #[\Testo\Test]
    public function testUnmarshalling(): void
    {
        $dto = $this->unmarshal([
            'foo' => ['foo'],
            'bar' => ['bar'],
            'baz' => null,
            'autoArray' => ['foo'],
            'nullableFoo' => ['bar'],
            'nullableBar' => null,
            'iterable' => ['it'],
            'iterableNullable' => ['itn'],
            'assoc' => ['foo' => 'bar'],
            'assocOfType' => ['key' => ['foo' => 'bar']],
        ], new ArrayDto());

        \Testo\Assert::same($dto->foo, ['foo']);
        \Testo\Assert::same($dto->bar, ['bar']);
        \Testo\Assert::same($dto->baz, null);
        \Testo\Assert::same($dto->autoArray, ['foo']);
        \Testo\Assert::same($dto->nullableFoo, ['bar']);
        \Testo\Assert::same($dto->iterable, ['it']);
        \Testo\Assert::same($dto->iterableNullable, ['itn']);
        \Testo\Assert::same($dto->nullableBar, null);
        \Testo\Assert::same($dto->assoc, ['foo' => 'bar']);
        \Testo\Assert::equals($dto->assocOfType, ['key' => (object)['foo' => 'bar']]);
    }

    #[\Testo\Test]
    public function testSetNullToNotNullable(): void
    {
        $dto = $this->unmarshal([
            'foo' => null,
        ], new ArrayDto());

        \Testo\Assert::same($dto->foo, []);
    }

    protected function getTypeMatchers(): array
    {
        return [
            ArrayType::class,
        ];
    }
}
