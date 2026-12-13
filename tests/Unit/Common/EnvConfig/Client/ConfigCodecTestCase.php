<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Common\EnvConfig\Client;

use Temporal\Common\EnvConfig\Client\ConfigCodec;

#[\Testo\Codecov\Covers(ConfigCodec::class)]
final class ConfigCodecTestCase
{
    #[\Testo\Test]
    public function testConstructorInitializesProperties(): void
    {
        // Arrange & Act
        $codec = new ConfigCodec(
            endpoint: 'https://codec.example.com',
            auth: 'Bearer token123',
        );

        // Assert
        \Testo\Assert::same($codec->endpoint, 'https://codec.example.com');
        \Testo\Assert::same($codec->auth, 'Bearer token123');
    }

    #[\Testo\Test]
    public function testConstructorWithNullValues(): void
    {
        // Arrange & Act
        $codec = new ConfigCodec();

        // Assert
        \Testo\Assert::null($codec->endpoint);
        \Testo\Assert::null($codec->auth);
    }

    #[\Testo\Test]
    public function testMergeWithOverridesEndpoint(): void
    {
        // Arrange
        $base = new ConfigCodec(
            endpoint: 'https://old.example.com',
            auth: 'Bearer old-token',
        );
        $override = new ConfigCodec(
            endpoint: 'https://new.example.com',
            auth: null,
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->endpoint, 'https://new.example.com');
        \Testo\Assert::same($merged->auth, 'Bearer old-token');
    }

    #[\Testo\Test]
    public function testMergeWithOverridesAuth(): void
    {
        // Arrange
        $base = new ConfigCodec(
            endpoint: 'https://codec.example.com',
            auth: 'Bearer old-token',
        );
        $override = new ConfigCodec(
            endpoint: null,
            auth: 'Bearer new-token',
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->endpoint, 'https://codec.example.com');
        \Testo\Assert::same($merged->auth, 'Bearer new-token');
    }

    #[\Testo\Test]
    public function testMergeWithOverridesBothValues(): void
    {
        // Arrange
        $base = new ConfigCodec(
            endpoint: 'https://old.example.com',
            auth: 'Bearer old-token',
        );
        $override = new ConfigCodec(
            endpoint: 'https://new.example.com',
            auth: 'Bearer new-token',
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->endpoint, 'https://new.example.com');
        \Testo\Assert::same($merged->auth, 'Bearer new-token');
    }

    #[\Testo\Test]
    public function testMergeWithNullOverrideKeepsBaseValues(): void
    {
        // Arrange
        $base = new ConfigCodec(
            endpoint: 'https://codec.example.com',
            auth: 'Bearer token123',
        );
        $override = new ConfigCodec();

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->endpoint, 'https://codec.example.com');
        \Testo\Assert::same($merged->auth, 'Bearer token123');
    }

    #[\Testo\Test]
    public function testPropertiesAreReadonly(): void
    {
        // Arrange
        $codec = new ConfigCodec(
            endpoint: 'https://codec.example.com',
            auth: 'Bearer token123',
        );

        // Assert
        $reflection = new \ReflectionClass($codec);
        $endpointProperty = $reflection->getProperty('endpoint');
        $authProperty = $reflection->getProperty('auth');

        \Testo\Assert::true($endpointProperty->isReadOnly());
        \Testo\Assert::true($authProperty->isReadOnly());
    }
}
