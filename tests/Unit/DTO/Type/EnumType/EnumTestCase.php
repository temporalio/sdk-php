<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO\Type\EnumType;

use Temporal\Internal\Marshaller\Type\EnumType;
use Temporal\Tests\Unit\DTO\AbstractDTOMarshalling;
use Temporal\Tests\Unit\DTO\Type\EnumType\Stub\EnumDto;
use Temporal\Tests\Unit\DTO\Type\EnumType\Stub\ScalarEnum;
use Temporal\Tests\Unit\DTO\Type\EnumType\Stub\SimpleEnum;

class EnumTestCase extends AbstractDTOMarshalling
{
    #[\Testo\Test]
    public function testMarshal(): void
    {
        $dto = new EnumDto();
        $dto->simpleEnum = SimpleEnum::TEST;
        $dto->scalarEnum = ScalarEnum::TESTED_ENUM;
        $dto->autoSimpleEnum = SimpleEnum::TEST;
        $dto->autoScalarEnum = ScalarEnum::TESTED_ENUM;
        $dto->nullable = null;

        $result = $this->marshal($dto);
        \Testo\Assert::same($result['simpleEnum'], ['name' => 'TEST']);
        \Testo\Assert::same($result['scalarEnum'], ['name' => 'TESTED_ENUM', 'value' => 'tested']);
        \Testo\Assert::same($result['autoSimpleEnum'], ['name' => 'TEST']);
        \Testo\Assert::same($result['autoScalarEnum'], ['name' => 'TESTED_ENUM', 'value' => 'tested']);
        \Testo\Assert::null($result['nullable']);
    }

    #[\Testo\Test]
    public function testMarshalEnumIntoNullable(): void
    {
        $dto = new EnumDto();
        $dto->nullable = ScalarEnum::TESTED_ENUM;

        $result = $this->marshal($dto);
        \Testo\Assert::same($result['nullable'], ['name' => 'TESTED_ENUM', 'value' => 'tested']);
    }

    #[\Testo\Test]
    public function testUnmarshalBackedEnumUsingScalarValue(): void
    {
        $dto = $this->unmarshal([
            'scalarEnum' => ScalarEnum::TESTED_ENUM->value,
        ], new EnumDto());

        \Testo\Assert::same($dto->scalarEnum, ScalarEnum::TESTED_ENUM);
    }

    #[\Testo\Test]
    public function testUnmarshalBackedEnumUsingValueInArray(): void
    {
        $dto = $this->unmarshal([
            'scalarEnum' => ['value' => ScalarEnum::TESTED_ENUM->value],
        ], new EnumDto());

        \Testo\Assert::same($dto->scalarEnum, ScalarEnum::TESTED_ENUM);
    }

    #[\Testo\Test]
    public function testUnmarshalEnumUsingNameInArray(): void
    {
        $dto = $this->unmarshal([
            'simpleEnum' => ['name' => SimpleEnum::TEST->name],
        ], new EnumDto());

        \Testo\Assert::same($dto->simpleEnum, SimpleEnum::TEST);
    }

    #[\Testo\Test]
    public function testUnmarshalNonBackedEnumUsingScalarArgument(): void
    {
        try {
            $this->unmarshal([
                'simpleEnum' => SimpleEnum::TEST->name,
            ], new EnumDto());

            \Testo\Assert::fail('Expected exception');
        } catch (\Throwable $e) {
            \Testo\Assert::instanceOf($e->getPrevious(), \InvalidArgumentException::class);
        }
    }

    #[\Testo\Test]
    public function testMarshalAndUnmarshalSame(): void
    {
        $dto = new EnumDTO();
        $dto->simpleEnum = SimpleEnum::TEST;
        $dto->scalarEnum = ScalarEnum::TESTED_ENUM;
        $dto->autoSimpleEnum = SimpleEnum::TEST;
        $dto->autoScalarEnum = ScalarEnum::TESTED_ENUM;
        $dto->nullable = null;

        $result = $this->marshal($dto);
        $unmarshal = $this->unmarshal($result, new EnumDTO());

        \Testo\Assert::equals($unmarshal, $dto);
    }

    #[\Testo\Test]
    public function testUnmarshalNullToNotNullable(): void
    {
        try {
            $this->unmarshal([
                'autoSimpleEnum' => null,
            ], new EnumDto());

            \Testo\Assert::fail('Null value should not be allowed.');
        } catch (\Throwable $e) {
            \Testo\Assert::string($e->getMessage())->contains('`autoSimpleEnum`');
            \Testo\Assert::instanceOf($e->getPrevious(), \InvalidArgumentException::class);
            \Testo\Assert::string($e->getPrevious()->getMessage())->contains('Invalid Enum value');
        }
    }

    protected function getTypeMatchers(): array
    {
        return [
            EnumType::class,
        ];
    }
}
