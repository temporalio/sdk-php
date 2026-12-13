<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\CodecSharedKey;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Common\V1\Payload;
use Temporal\Tests\Parity\Framework\AbstractParityScenarioTest;

use function Temporal\Tests\Parity\CodecSharedKey\Php\decrypt_payload;

use const Temporal\Tests\Parity\CodecSharedKey\Php\ENCODING;

require_once __DIR__ . '/php/codec.php';

final class CodecSharedKeyTest extends AbstractParityScenarioTest
{
    public static function fixtures(): iterable
    {
        yield 'go' => [__DIR__ . '/fixtures/go.json'];
        yield 'java' => [__DIR__ . '/fixtures/java.json'];
        yield 'php' => [__DIR__ . '/fixtures/php.json'];
    }

    #[Test]
    #[DataProvider('fixtures')]
    public function sharedKeyDecryptsEveryPayload(string $fixture): void
    {
        $history = \json_decode(\file_get_contents($fixture), true, flags: \JSON_THROW_ON_ERROR);

        $plainTexts = \array_map(
            static fn(array $payload): string => decrypt_payload(new Payload([
                'metadata' => \array_map('base64_decode', $payload['metadata']),
                'data' => \base64_decode($payload['data']),
            ]))->getData(),
            self::encryptedPayloads($history),
        );

        self::assertSame(['"secret-input"', '"secret-input:processed"'], $plainTexts);
    }

    protected function fixtureJava(): string
    {
        return __DIR__ . '/fixtures/java.json';
    }

    protected function fixturePhp(): string
    {
        return __DIR__ . '/fixtures/php.json';
    }

    protected function fixtureGo(): ?string
    {
        return __DIR__ . '/fixtures/go.json';
    }

    private static function encryptedPayloads(array $node): array
    {
        if (isset($node['metadata']['encoding'], $node['data']) && \base64_decode($node['metadata']['encoding']) === ENCODING) {
            return [$node];
        }

        $payloads = [];
        foreach ($node as $child) {
            if (\is_array($child)) {
                \array_push($payloads, ...self::encryptedPayloads($child));
            }
        }

        return $payloads;
    }
}
