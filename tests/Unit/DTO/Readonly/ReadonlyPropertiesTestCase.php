<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO\Readonly;

use Temporal\DataConverter\DataConverter;
use Temporal\Tests\Unit\DTO\AbstractDTOMarshalling;

class ReadonlyPropertiesTestCase extends AbstractDTOMarshalling
{
    #[\Testo\Test]
    public function testMarshalling(): void
    {
        $dto = new ReadonlyPropertiesDTO(
            'promotedString',
            'secondPromotedString',
            'propertiesString',
        );

        $reflection = new \ReflectionClass(ReadonlyPropertiesDTO::class);

        $converter = DataConverter::createDefault();

        $payload = $converter->toPayload($dto);
        $fromPayload = $converter->fromPayload($payload, ReadonlyPropertiesDTO::class);

        \Testo\Assert::equals($fromPayload, $dto);

        $marshaled = $this->marshal($dto);
        $unmarshaled = $this->unmarshal(
            $marshaled,
            $reflection->newInstanceWithoutConstructor()
        );

        \Testo\Assert::equals($unmarshaled, $dto);
    }
}
