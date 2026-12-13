<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO\Type\EnumType;

use Temporal\Internal\Marshaller\Type\EnumValueType as EnumType;
use Temporal\Tests\Unit\DTO\AbstractDTOMarshalling;
use Temporal\Tests\Unit\DTO\Type\EnumType\Stub\EnumValueDto as EnumDto;
use Temporal\Tests\Unit\DTO\Type\EnumType\Stub\ScalarEnum;

class EnumValueTestCase extends AbstractDTOMarshalling
{
    #[\Testo\Test]
    public function testMarshal(): void
    {
        $dto = new EnumDto();
        $dto->scalarEnum = ScalarEnum::TESTED_ENUM;
        $dto->autoScalarEnum = ScalarEnum::TESTED_ENUM;
        $dto->nullable = null;

        $result = $this->marshal($dto);
        \Testo\Assert::same($result['scalarEnum'], 'tested');
        \Testo\Assert::same($result['autoScalarEnum'], 'tested');
        \Testo\Assert::null($result['nullable']);
    }

    #[\Testo\Test]
    public function testMarshalEnumIntoNullable(): void
    {
        $dto = new EnumDto();
        $dto->nullable = ScalarEnum::TESTED_ENUM;

        $result = $this->marshal($dto);
        \Testo\Assert::same($result['nullable'], 'tested');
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
    public function testUnmarshalEnumUsingNameInArray(): void
    {
        \Testo\Expect::exception(\Temporal\Exception\MarshallerException::class);

        $this->unmarshal([
            'scalarEnum' => ['name' => ScalarEnum::TESTED_ENUM->name],
        ], new EnumDto());
    }

    #[\Testo\Test]
    public function testMarshalAndUnmarshalSame(): void
    {
        $dto = new EnumDTO();
        $dto->scalarEnum = ScalarEnum::TESTED_ENUM;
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
                'autoScalarEnum' => null,
            ], new EnumDto());

            \Testo\Assert::fail('Null value should not be allowed.');
        } catch (\Throwable $e) {
            \Testo\Assert::string($e->getMessage())->contains('`autoScalarEnum`');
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
