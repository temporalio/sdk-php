<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter;

use Ramsey\Uuid\Uuid;
use Temporal\DataConverter\JsonConverter;
use Temporal\DataConverter\PayloadConverterInterface;
use Temporal\DataConverter\Type;
use Temporal\Tests\Unit\AbstractUnit;

#[\Testo\Filter\Group('unit', 'data-converter')]
class JsonConverterTestCase extends AbstractUnit
{
    protected function create(): PayloadConverterInterface
    {
        return new JsonConverter();
    }

    #[\Testo\Test]
    public function testUuidToPayload(): void
    {
        $converter = $this->create();

        $dto = Uuid::uuid4();

        $payload = $converter->toPayload($dto);

        \Testo\Assert::notNull($payload);
        \Testo\Assert::same($payload->getData(), \json_encode((string)$dto));
    }

    #[\Testo\Test]
    public function testNullFromPayload(): void
    {
        $converter = $this->create();
        $payload   = $converter->toPayload(null);

        \Testo\Assert::notNull($payload);

        $value = $converter->fromPayload($payload, new Type(Type::TYPE_STRING, allowsNull: true));

        \Testo\Assert::null($value);
    }
}
