<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Common\EnvConfig\Client;

use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClient;
use Temporal\Common\EnvConfig\Client\ConfigCodec;
use Temporal\Common\EnvConfig\Client\ConfigProfile;
use Temporal\Common\EnvConfig\Client\ConfigTls;
use Temporal\Common\EnvConfig\Exception\CodecNotSupportedException;

#[\Testo\Codecov\Covers(ConfigProfile::class)]
final class ConfigProfileTestCase
{
    public static function provideStringableApiKeys(): \Generator
    {
        yield 'string api key' => ['api-key-string', 'api-key-string'];
        yield 'stringable object' => [
            new class {
                public function __toString(): string
                {
                    return 'stringable-api-key';
                }
            },
            'stringable-api-key',
        ];
    }

    public static function provideGrpcMetaVariations(): \Generator
    {
        yield 'single value string' => [
            ['X-Custom-Header' => 'value'],
            ['x-custom-header' => ['value']],
        ];
        yield 'single value array' => [
            ['X-Custom-Header' => ['value']],
            ['x-custom-header' => ['value']],
        ];
        yield 'multiple values' => [
            ['X-Custom-Header' => ['value1', 'value2']],
            ['x-custom-header' => ['value1', 'value2']],
        ];
        yield 'mixed case keys normalized' => [
            ['Authorization' => 'Bearer token', 'X-API-Key' => 'key123'],
            ['authorization' => ['Bearer token'], 'x-api-key' => ['key123']],
        ];
    }

    #[\Testo\Test]
    public function testConstructorInitializesBasicProperties(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: 'test-key',
        );

        // Assert
        \Testo\Assert::same($profile->address, 'localhost:7233');
        \Testo\Assert::same($profile->namespace, 'default');
        \Testo\Assert::same($profile->apiKey, 'test-key');
    }

    #[\Testo\Test]
    public function testConstructorWithNullValues(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
        );

        // Assert
        \Testo\Assert::null($profile->address);
        \Testo\Assert::null($profile->namespace);
        \Testo\Assert::null($profile->apiKey);
        \Testo\Assert::null($profile->tlsConfig);
        \Testo\Assert::same($profile->grpcMeta, []);
        \Testo\Assert::null($profile->codecConfig);
    }

    #[\Testo\Test]
    public function testConstructorNormalizesEmptyStringToNull(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: '',
            namespace: '',
            apiKey: '',
        );

        // Assert
        \Testo\Assert::null($profile->address);
        \Testo\Assert::null($profile->namespace);
        \Testo\Assert::null($profile->apiKey);
    }

    #[\Testo\Test]
    public function testConstructorCreatesDefaultTlsWhenApiKeyIsProvided(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'cloud.temporal.io:7233',
            namespace: 'my-namespace',
            apiKey: 'api-key-123',
        );

        // Assert
        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::false($profile->tlsConfig->disabled);
        \Testo\Assert::null($profile->tlsConfig->rootCerts);
        \Testo\Assert::null($profile->tlsConfig->privateKey);
        \Testo\Assert::null($profile->tlsConfig->certChain);
        \Testo\Assert::null($profile->tlsConfig->serverName);
    }

    #[\Testo\Test]
    public function testConstructorDoesNotCreateDefaultTlsWhenNoApiKey(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
        );

        // Assert
        \Testo\Assert::null($profile->tlsConfig);
    }

    #[\Testo\Test]
    public function testConstructorUsesProvidedTlsConfigOverDefault(): void
    {
        // Arrange
        $tlsConfig = new ConfigTls(
            disabled: true,
            rootCerts: 'ca.pem',
            privateKey: 'key.pem',
            certChain: 'cert.pem',
            serverName: 'custom-server',
        );

        // Act
        $profile = new ConfigProfile(
            address: 'cloud.temporal.io:7233',
            namespace: 'my-namespace',
            apiKey: 'api-key-123',
            tlsConfig: $tlsConfig,
        );

        // Assert
        \Testo\Assert::same($profile->tlsConfig, $tlsConfig);
        \Testo\Assert::true($profile->tlsConfig->disabled);
        \Testo\Assert::same($profile->tlsConfig->rootCerts, 'ca.pem');
    }

    #[\Testo\Test]
    public function testConstructorNormalizesGrpcMetaKeysToLowercase(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            grpcMeta: [
                'X-Custom-Header' => 'value1',
                'Authorization' => 'Bearer token',
            ],
        );

        // Assert
        \Testo\Assert::same($profile->grpcMeta, [
            'x-custom-header' => ['value1'],
            'authorization' => ['Bearer token'],
        ]);
    }

    #[\Testo\Test]
    public function testConstructorConvertsGrpcMetaStringsToArrays(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            grpcMeta: [
                'header1' => 'single-value',
                'header2' => ['array-value'],
            ],
        );

        // Assert
        \Testo\Assert::same($profile->grpcMeta, [
            'header1' => ['single-value'],
            'header2' => ['array-value'],
        ]);
    }

    #[\Testo\Data\DataProvider('provideStringableApiKeys')]
    #[\Testo\Test]
    public function testConstructorAcceptsStringableApiKey(
        string|\Stringable $apiKey,
        string $expectedString,
    ): void {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: $apiKey,
        );

        // Assert
        \Testo\Assert::same((string) $profile->apiKey, $expectedString);
    }

    #[\Testo\Data\DataProvider('provideGrpcMetaVariations')]
    #[\Testo\Test]
    public function testConstructorHandlesGrpcMetaVariations(
        array $input,
        array $expected,
    ): void {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            grpcMeta: $input,
        );

        // Assert
        \Testo\Assert::same($profile->grpcMeta, $expected);
    }

    #[\Testo\Test]
    public function testConstructorThrowsExceptionWhenCodecEndpointIsSet(): void
    {
        // Arrange
        $codecConfig = new ConfigCodec(
            endpoint: 'https://codec.example.com',
            auth: null,
        );

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            codecConfig: $codecConfig,
        );
    }

    #[\Testo\Test]
    public function testConstructorThrowsExceptionWhenCodecAuthIsSet(): void
    {
        // Arrange
        $codecConfig = new ConfigCodec(
            endpoint: null,
            auth: 'Bearer token123',
        );

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            codecConfig: $codecConfig,
        );
    }

    #[\Testo\Test]
    public function testConstructorThrowsExceptionWhenBothCodecFieldsAreSet(): void
    {
        // Arrange
        $codecConfig = new ConfigCodec(
            endpoint: 'https://codec.example.com',
            auth: 'Bearer token123',
        );

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            codecConfig: $codecConfig,
        );
    }

    #[\Testo\Test]
    public function testConstructorDoesNotThrowExceptionForEmptyCodec(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            codecConfig: new ConfigCodec(),
        );

        // Assert
        \Testo\Assert::instanceOf($profile->codecConfig, ConfigCodec::class);
    }

    #[\Testo\Test]
    public function testMergeWithOverridesAddress(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'old-address:7233',
            namespace: 'old-namespace',
            apiKey: 'old-key',
        );
        $override = new ConfigProfile(
            address: 'new-address:7233',
            namespace: null,
            apiKey: null,
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->address, 'new-address:7233');
        \Testo\Assert::same($merged->namespace, 'old-namespace');
        \Testo\Assert::same($merged->apiKey, 'old-key');
    }

    #[\Testo\Test]
    public function testMergeWithOverridesNamespace(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'old-namespace',
            apiKey: null,
        );
        $override = new ConfigProfile(
            address: null,
            namespace: 'new-namespace',
            apiKey: null,
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->address, 'localhost:7233');
        \Testo\Assert::same($merged->namespace, 'new-namespace');
    }

    #[\Testo\Test]
    public function testMergeWithOverridesApiKey(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: 'old-key',
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: 'new-key',
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->apiKey, 'new-key');
    }

    #[\Testo\Test]
    public function testMergeWithMergesTlsConfigs(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            tlsConfig: new ConfigTls(
                disabled: false,
                rootCerts: 'old-ca.pem',
                privateKey: 'old-key.pem',
            ),
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            tlsConfig: new ConfigTls(
                disabled: true,
                rootCerts: 'new-ca.pem',
            ),
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::instanceOf($merged->tlsConfig, ConfigTls::class);
        \Testo\Assert::true($merged->tlsConfig->disabled);
        \Testo\Assert::same($merged->tlsConfig->rootCerts, 'new-ca.pem');
        \Testo\Assert::same($merged->tlsConfig->privateKey, 'old-key.pem');
    }

    #[\Testo\Test]
    public function testMergeWithMergesGrpcMeta(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            grpcMeta: [
                'header1' => ['value1'],
                'header2' => ['value2'],
            ],
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            grpcMeta: [
                'header2' => ['new-value2'],
                'header3' => ['value3'],
            ],
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->grpcMeta, [
            'header1' => ['value1'],
            'header2' => ['new-value2'],
            'header3' => ['value3'],
        ]);
    }

    #[\Testo\Test]
    public function testMergeWithNullOverrideKeepsBaseValues(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: 'api-key',
            tlsConfig: new ConfigTls(disabled: false),
            grpcMeta: ['header1' => ['value1']],
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::same($merged->address, 'localhost:7233');
        \Testo\Assert::same($merged->namespace, 'default');
        \Testo\Assert::same($merged->apiKey, 'api-key');
        \Testo\Assert::instanceOf($merged->tlsConfig, ConfigTls::class);
        \Testo\Assert::same($merged->grpcMeta, ['header1' => ['value1']]);
    }

    #[\Testo\Test]
    public function testToClientOptionsWithNamespace(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'my-namespace',
            apiKey: null,
        );

        // Act
        $options = $profile->toClientOptions();

        // Assert
        \Testo\Assert::instanceOf($options, ClientOptions::class);
        \Testo\Assert::same($options->namespace, 'my-namespace');
    }

    #[\Testo\Test]
    public function testToClientOptionsWithoutNamespace(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: null,
            apiKey: null,
        );

        // Act
        $options = $profile->toClientOptions();

        // Assert
        \Testo\Assert::instanceOf($options, ClientOptions::class);
        \Testo\Assert::same($options->namespace, 'default');
    }

    #[\Testo\Test]
    public function testToServiceClientThrowsExceptionWhenAddressIsNull(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: null,
            namespace: 'default',
            apiKey: null,
        );

        // Assert
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Address is required to create ServiceClient');

        // Act
        $profile->toServiceClient();
    }

    #[\Testo\Test]
    public function testToServiceClientCreatesClientWithoutTls(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testToServiceClientCreatesClientWithTls(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            tlsConfig: new ConfigTls(disabled: false),
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testToServiceClientCreatesClientWithDisabledTls(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            tlsConfig: new ConfigTls(disabled: true),
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testToServiceClientCreatesClientWithApiKey(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'cloud.temporal.io:7233',
            namespace: 'my-namespace',
            apiKey: 'my-api-key',
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testToServiceClientCreatesClientWithFullTlsConfig(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            tlsConfig: new ConfigTls(
                disabled: false,
                rootCerts: 'ca.pem',
                privateKey: 'key.pem',
                certChain: 'cert.pem',
                serverName: 'custom-server',
            ),
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testToServiceClientCreatesClientWithGrpcMeta(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            grpcMeta: [
                'x-custom-header' => ['custom-value'],
                'authorization' => ['Bearer token'],
            ],
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
        $metadata = $client->getContext()->getMetadata();
        \Testo\Assert::array($metadata)->hasKeys('x-custom-header');
        \Testo\Assert::same($metadata['x-custom-header'], ['custom-value']);
        \Testo\Assert::array($metadata)->hasKeys('authorization');
        \Testo\Assert::same($metadata['authorization'], ['Bearer token']);
    }

    #[\Testo\Test]
    public function testToServiceClientCreatesClientWithAllFeatures(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'cloud.temporal.io:7233',
            namespace: 'my-namespace',
            apiKey: 'my-api-key',
            tlsConfig: new ConfigTls(
                disabled: false,
                rootCerts: 'ca.pem',
                privateKey: 'key.pem',
                certChain: 'cert.pem',
                serverName: 'temporal.cloud',
            ),
            grpcMeta: [
                'x-custom-header' => ['custom-value'],
            ],
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testPropertiesAreReadonly(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: 'test-key',
        );

        // Assert
        $reflection = new \ReflectionClass($profile);

        $addressProperty = $reflection->getProperty('address');
        \Testo\Assert::true($addressProperty->isReadOnly());

        $namespaceProperty = $reflection->getProperty('namespace');
        \Testo\Assert::true($namespaceProperty->isReadOnly());

        $apiKeyProperty = $reflection->getProperty('apiKey');
        \Testo\Assert::true($apiKeyProperty->isReadOnly());

        $tlsConfigProperty = $reflection->getProperty('tlsConfig');
        \Testo\Assert::true($tlsConfigProperty->isReadOnly());

        $grpcMetaProperty = $reflection->getProperty('grpcMeta');
        \Testo\Assert::true($grpcMetaProperty->isReadOnly());

        $codecConfigProperty = $reflection->getProperty('codecConfig');
        \Testo\Assert::true($codecConfigProperty->isReadOnly());
    }

    #[\Testo\Test]
    public function testMergeWithHandlesBothTlsConfigsNull(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            tlsConfig: null,
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            tlsConfig: null,
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::null($merged->tlsConfig);
    }

    #[\Testo\Test]
    public function testMergeWithHandlesBaseTlsConfigNull(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            tlsConfig: null,
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            tlsConfig: new ConfigTls(disabled: false),
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::instanceOf($merged->tlsConfig, ConfigTls::class);
        \Testo\Assert::false($merged->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testMergeWithHandlesOverrideTlsConfigNull(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            tlsConfig: new ConfigTls(disabled: true),
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            tlsConfig: null,
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::instanceOf($merged->tlsConfig, ConfigTls::class);
        \Testo\Assert::true($merged->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testMergeWithHandlesBothCodecConfigsNull(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            codecConfig: null,
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            codecConfig: null,
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::null($merged->codecConfig);
    }

    #[\Testo\Test]
    public function testMergeWithHandlesBaseCodecConfigNull(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            codecConfig: null,
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            codecConfig: new ConfigCodec(),
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::instanceOf($merged->codecConfig, ConfigCodec::class);
    }

    #[\Testo\Test]
    public function testMergeWithHandlesOverrideCodecConfigNull(): void
    {
        // Arrange
        $base = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            codecConfig: new ConfigCodec(),
        );
        $override = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            codecConfig: null,
        );

        // Act
        $merged = $base->mergeWith($override);

        // Assert
        \Testo\Assert::instanceOf($merged->codecConfig, ConfigCodec::class);
    }

    #[\Testo\Test]
    public function testConstructorWithEmptyGrpcMeta(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            grpcMeta: [],
        );

        // Assert
        \Testo\Assert::same($profile->grpcMeta, []);
    }

    #[\Testo\Test]
    public function testToServiceClientWithEmptyGrpcMeta(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: 'localhost:7233',
            namespace: 'default',
            apiKey: null,
            grpcMeta: [],
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }
}