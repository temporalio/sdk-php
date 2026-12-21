<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker\Transport\Codec;

use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\ProtocolException;
use Temporal\Interceptor\Header;
use Temporal\Internal\Transport\Request\ExecuteActivity;
use Temporal\Worker\Transport\Codec\ProtoCodec;

final class ProtoCodecTestCase extends TestCase
{
    public function testEncodeReportsMalformedUtf8InRequestOptions(): void
    {
        $codec = new ProtoCodec(DataConverter::createDefault());
        $command = new ExecuteActivity(
            'a',
            EncodedValues::empty(),
            ['options' => ['Summary' => "bad \xB1"]],
            Header::empty(),
        );

        try {
            $codec->encode([$command]);
        } catch (ProtocolException $e) {
            self::assertSame('Malformed UTF-8 characters, possibly incorrectly encoded', $e->getMessage());
            return;
        }

        self::fail('The codec must reject malformed UTF-8 in the request options.');
    }
}
