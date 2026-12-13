<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter;

use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodingKeys;
use Temporal\DataConverter\RawValue;
use Temporal\Tests\Unit\AbstractUnit;

#[\Testo\Filter\Group('unit', 'data-converter')]
class RawValueConverterTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testRawPayloadEncoding(): void
    {
        // A raw value is passed through verbatim, metadata included.
        $innerPayload = new Payload([
            'data' => 1,
            'metadata' => [EncodingKeys::METADATA_ENCODING_KEY => EncodingKeys::METADATA_ENCODING_RAW_VALUE],
        ]);
        $message = new RawValue($innerPayload);

        $payload = DataConverter::createDefault()->toPayload($message);

        \Testo\Assert::same($payload, $innerPayload);
        \Testo\Assert::same($payload->getMetadata()[EncodingKeys::METADATA_ENCODING_KEY], EncodingKeys::METADATA_ENCODING_RAW_VALUE);
    }

    #[\Testo\Test]
    public function testRawPayloadDecoding(): void
    {
        $innerPayload = new Payload(['data' => 1]);
        $message = new RawValue($innerPayload);

        $encoded = DataConverter::createDefault()->toPayload($message);
        $decoded = DataConverter::createDefault()->fromPayload($encoded, RawValue::class);

        \Testo\Assert::instanceOf($decoded, RawValue::class);
        \Testo\Assert::same($encoded, $decoded->getPayload());
    }

    protected function create(): DataConverterInterface
    {
        return DataConverter::createDefault();
    }
}
