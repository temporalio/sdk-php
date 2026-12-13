<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Common\EnvConfig\Client;

use Temporal\Common\EnvConfig\Client\ConfigCodec;
use Temporal\Common\EnvConfig\Client\ConfigEnv;
use Temporal\Common\EnvConfig\Client\ConfigProfile;
use Temporal\Common\EnvConfig\Exception\CodecNotSupportedException;

#[\Testo\Codecov\Covers(ConfigEnv::class)]
final class ConfigEnvTestCase
{
    private array $env;

    public static function provideAddressFormats(): \Generator
    {
        yield 'localhost with port' => ['localhost:7233'];
        yield 'IP address with port' => ['127.0.0.1:7233'];
        yield 'domain with port' => ['temporal.example.com:7233'];
        yield 'cloud endpoint' => ['my-namespace.tmprl.cloud:7233'];
        yield 'hostname without port' => ['temporal-server'];
    }

    public static function provideBooleanValues(): \Generator
    {
        yield 'true string' => ['true', false];
        yield 'false string' => ['false', true];
        yield '1 numeric' => ['1', false];
        yield '0 numeric' => ['0', true];
        yield 'yes string' => ['yes', false];
        yield 'no string' => ['no', true];
        yield 'on string' => ['on', false];
        yield 'off string' => ['off', true];
    }

    #[\Testo\Test]
    public function testEmptyEnvironment(): void
    {
        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::null($config->currentProfile);
        \Testo\Assert::null($config->configFile);
        \Testo\Assert::instanceOf($config->profile, ConfigProfile::class);
        \Testo\Assert::null($config->profile->address);
        \Testo\Assert::null($config->profile->namespace);
        \Testo\Assert::null($config->profile->apiKey);
        \Testo\Assert::null($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->grpcMeta, []);
    }

    #[\Testo\Test]
    public function testReadTemporalAddress(): void
    {
        $this->env['TEMPORAL_ADDRESS'] = 'localhost:7233';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->address, 'localhost:7233');
    }

    #[\Testo\Test]
    public function testReadTemporalNamespace(): void
    {
        $this->env['TEMPORAL_NAMESPACE'] = 'my-namespace';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->namespace, 'my-namespace');
    }

    #[\Testo\Test]
    public function testReadTemporalApiKey(): void
    {
        $this->env['TEMPORAL_API_KEY'] = 'secret-key-123';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->apiKey, 'secret-key-123');
    }

    #[\Testo\Test]
    public function testReadTemporalProfile(): void
    {
        $this->env['TEMPORAL_PROFILE'] = 'production';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->currentProfile, 'production');
    }

    #[\Testo\Test]
    public function testReadTemporalConfigFile(): void
    {
        $this->env['TEMPORAL_CONFIG_FILE'] = '/path/to/config.toml';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->configFile, '/path/to/config.toml');
    }

    #[\Testo\Test]
    public function testReadMultipleEnvironmentVariables(): void
    {
        $this->env['TEMPORAL_ADDRESS'] = 'cloud.temporal.io:7233';
        $this->env['TEMPORAL_NAMESPACE'] = 'production-ns';
        $this->env['TEMPORAL_API_KEY'] = 'prod-key';
        $this->env['TEMPORAL_PROFILE'] = 'cloud';
        $this->env['TEMPORAL_CONFIG_FILE'] = '/etc/temporal/config.toml';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->address, 'cloud.temporal.io:7233');
        \Testo\Assert::same($config->profile->namespace, 'production-ns');
        \Testo\Assert::same($config->profile->apiKey, 'prod-key');
        \Testo\Assert::same($config->currentProfile, 'cloud');
        \Testo\Assert::same($config->configFile, '/etc/temporal/config.toml');
    }

    #[\Testo\Data\DataProvider('provideAddressFormats')]
    #[\Testo\Test]
    public function testAddressFormatVariations(string $address): void
    {
        $this->env['TEMPORAL_ADDRESS'] = $address;

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->address, $address);
    }

    #[\Testo\Test]
    public function testTlsConfigNotSetReturnsNull(): void
    {
        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::null($config->profile->tlsConfig);
    }

    #[\Testo\Test]
    public function testTlsEnabledAsBoolean(): void
    {
        $this->env['TEMPORAL_TLS'] = 'true';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::false($config->profile->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testTlsDisabledAsBoolean(): void
    {
        $this->env['TEMPORAL_TLS'] = 'false';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::true($config->profile->tlsConfig->disabled);
    }

    #[\Testo\Data\DataProvider('provideBooleanValues')]
    #[\Testo\Test]
    public function testTlsBooleanVariations(string $value, bool $expectedDisabled): void
    {
        $this->env['TEMPORAL_TLS'] = $value;

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->tlsConfig->disabled, $expectedDisabled);
    }

    #[\Testo\Test]
    public function testTlsClientCertPath(): void
    {
        $this->env['TEMPORAL_TLS_CLIENT_CERT_PATH'] = '/path/to/client.crt';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->tlsConfig->certChain, '/path/to/client.crt');
    }

    #[\Testo\Test]
    public function testTlsClientKeyPath(): void
    {
        $this->env['TEMPORAL_TLS_CLIENT_KEY_PATH'] = '/path/to/client.key';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->tlsConfig->privateKey, '/path/to/client.key');
    }

    #[\Testo\Test]
    public function testTlsServerCaCertPath(): void
    {
        $this->env['TEMPORAL_TLS_SERVER_CA_CERT_PATH'] = '/path/to/ca.crt';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->tlsConfig->rootCerts, '/path/to/ca.crt');
    }

    #[\Testo\Test]
    public function testTlsServerName(): void
    {
        $this->env['TEMPORAL_TLS_SERVER_NAME'] = 'temporal.example.com';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->tlsConfig->serverName, 'temporal.example.com');
    }

    #[\Testo\Test]
    public function testTlsFullConfiguration(): void
    {
        $this->env['TEMPORAL_TLS'] = 'true';
        $this->env['TEMPORAL_TLS_CLIENT_CERT_PATH'] = '/certs/client.crt';
        $this->env['TEMPORAL_TLS_CLIENT_KEY_PATH'] = '/certs/client.key';
        $this->env['TEMPORAL_TLS_SERVER_CA_CERT_PATH'] = '/certs/ca.crt';
        $this->env['TEMPORAL_TLS_SERVER_NAME'] = 'my-temporal.cloud';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::false($config->profile->tlsConfig->disabled);
        \Testo\Assert::same($config->profile->tlsConfig->certChain, '/certs/client.crt');
        \Testo\Assert::same($config->profile->tlsConfig->privateKey, '/certs/client.key');
        \Testo\Assert::same($config->profile->tlsConfig->rootCerts, '/certs/ca.crt');
        \Testo\Assert::same($config->profile->tlsConfig->serverName, 'my-temporal.cloud');
    }

    #[\Testo\Test]
    public function testTlsConfigWithOnlyCertificates(): void
    {
        $this->env['TEMPORAL_TLS_CLIENT_CERT_PATH'] = '/certs/client.crt';
        $this->env['TEMPORAL_TLS_CLIENT_KEY_PATH'] = '/certs/client.key';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::null($config->profile->tlsConfig->disabled);
        \Testo\Assert::same($config->profile->tlsConfig->certChain, '/certs/client.crt');
        \Testo\Assert::same($config->profile->tlsConfig->privateKey, '/certs/client.key');
        \Testo\Assert::null($config->profile->tlsConfig->rootCerts);
        \Testo\Assert::null($config->profile->tlsConfig->serverName);
    }

    #[\Testo\Test]
    public function testTlsClientCertData(): void
    {
        $this->env['TEMPORAL_TLS_CLIENT_CERT_DATA'] = '-----BEGIN CERTIFICATE-----';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->tlsConfig->certChain, '-----BEGIN CERTIFICATE-----');
    }

    #[\Testo\Test]
    public function testTlsClientKeyData(): void
    {
        $this->env['TEMPORAL_TLS_CLIENT_KEY_DATA'] = '-----BEGIN PRIVATE KEY-----';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->tlsConfig->privateKey, '-----BEGIN PRIVATE KEY-----');
    }

    #[\Testo\Test]
    public function testTlsServerCaCertData(): void
    {
        $this->env['TEMPORAL_TLS_SERVER_CA_CERT_DATA'] = '-----BEGIN CERTIFICATE-----';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::same($config->profile->tlsConfig->rootCerts, '-----BEGIN CERTIFICATE-----');
    }

    #[\Testo\Test]
    public function testTlsFullConfigurationWithData(): void
    {
        $this->env['TEMPORAL_TLS'] = 'true';
        $this->env['TEMPORAL_TLS_CLIENT_CERT_DATA'] = '-----BEGIN CERTIFICATE-----\ncert-data\n-----END CERTIFICATE-----';
        $this->env['TEMPORAL_TLS_CLIENT_KEY_DATA'] = '-----BEGIN PRIVATE KEY-----\nkey-data\n-----END PRIVATE KEY-----';
        $this->env['TEMPORAL_TLS_SERVER_CA_CERT_DATA'] = '-----BEGIN CA CERT-----\nca-data\n-----END CA CERT-----';
        $this->env['TEMPORAL_TLS_SERVER_NAME'] = 'temporal.cloud';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::notNull($config->profile->tlsConfig);
        \Testo\Assert::false($config->profile->tlsConfig->disabled);
        \Testo\Assert::same($config->profile->tlsConfig->certChain, '-----BEGIN CERTIFICATE-----\ncert-data\n-----END CERTIFICATE-----');
        \Testo\Assert::same($config->profile->tlsConfig->privateKey, '-----BEGIN PRIVATE KEY-----\nkey-data\n-----END PRIVATE KEY-----');
        \Testo\Assert::same($config->profile->tlsConfig->rootCerts, '-----BEGIN CA CERT-----\nca-data\n-----END CA CERT-----');
        \Testo\Assert::same($config->profile->tlsConfig->serverName, 'temporal.cloud');
    }

    #[\Testo\Test]
    public function testTlsClientCertPathAndDataConflict(): void
    {
        $this->env['TEMPORAL_TLS_CLIENT_CERT_PATH'] = '/path/to/cert.crt';
        $this->env['TEMPORAL_TLS_CLIENT_CERT_DATA'] = '-----BEGIN CERTIFICATE-----';

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Cannot specify both TEMPORAL_TLS_CLIENT_CERT_PATH and TEMPORAL_TLS_CLIENT_CERT_DATA.');

        ConfigEnv::fromEnv($this->env);
    }

    #[\Testo\Test]
    public function testTlsClientKeyPathAndDataConflict(): void
    {
        $this->env['TEMPORAL_TLS_CLIENT_KEY_PATH'] = '/path/to/key.key';
        $this->env['TEMPORAL_TLS_CLIENT_KEY_DATA'] = '-----BEGIN PRIVATE KEY-----';

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Cannot specify both TEMPORAL_TLS_CLIENT_KEY_PATH and TEMPORAL_TLS_CLIENT_KEY_DATA.');

        ConfigEnv::fromEnv($this->env);
    }

    #[\Testo\Test]
    public function testTlsServerCaCertPathAndDataConflict(): void
    {
        $this->env['TEMPORAL_TLS_SERVER_CA_CERT_PATH'] = '/path/to/ca.crt';
        $this->env['TEMPORAL_TLS_SERVER_CA_CERT_DATA'] = '-----BEGIN CERTIFICATE-----';

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Cannot specify both TEMPORAL_TLS_SERVER_CA_CERT_PATH and TEMPORAL_TLS_SERVER_CA_CERT_DATA.');

        ConfigEnv::fromEnv($this->env);
    }

    #[\Testo\Test]
    public function testGrpcMetaEmpty(): void
    {
        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->grpcMeta, []);
    }

    #[\Testo\Test]
    public function testGrpcMetaSingleHeader(): void
    {
        $this->env['TEMPORAL_GRPC_META_X_CUSTOM_HEADER'] = 'custom-value';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->grpcMeta, ['x-custom-header' => ['custom-value']]);
    }

    #[\Testo\Test]
    public function testGrpcMetaMultipleHeaders(): void
    {
        $this->env['TEMPORAL_GRPC_META_X_API_KEY'] = 'secret-key';
        $this->env['TEMPORAL_GRPC_META_X_CLIENT_ID'] = 'client-123';
        $this->env['TEMPORAL_GRPC_META_X_REQUEST_ID'] = 'req-456';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->grpcMeta, [
            'x-api-key' => ['secret-key'],
            'x-client-id' => ['client-123'],
            'x-request-id' => ['req-456'],
        ]);
    }

    #[\Testo\Test]
    public function testGrpcMetaWithSpecialCharacters(): void
    {
        $this->env['TEMPORAL_GRPC_META_AUTHORIZATION'] = 'Bearer token123';
        $this->env['TEMPORAL_GRPC_META_CONTENT_TYPE'] = 'application/json';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->grpcMeta, [
            'authorization' => ['Bearer token123'],
            'content-type' => ['application/json'],
        ]);
    }

    #[\Testo\Test]
    public function testGrpcMetaDoesNotIncludeOtherTemporalVars(): void
    {
        $this->env['TEMPORAL_ADDRESS'] = 'localhost:7233';
        $this->env['TEMPORAL_NAMESPACE'] = 'default';
        $this->env['TEMPORAL_GRPC_META_X_CUSTOM'] = 'value';

        $config = ConfigEnv::fromEnv($this->env);

        \Testo\Assert::same($config->profile->grpcMeta, ['x-custom' => ['value']]);
    }

    #[\Testo\Test]
    public function testThrowsExceptionWhenCodecEndpointIsSet(): void
    {
        // Arrange
        $this->env['TEMPORAL_CODEC_ENDPOINT'] = 'https://codec.example.com';

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigEnv::fromEnv($this->env);
    }

    #[\Testo\Test]
    public function testThrowsExceptionWhenCodecAuthIsSet(): void
    {
        // Arrange
        $this->env['TEMPORAL_CODEC_AUTH'] = 'Bearer token123';

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigEnv::fromEnv($this->env);
    }

    #[\Testo\Test]
    public function testThrowsExceptionWhenBothCodecVarsAreSet(): void
    {
        // Arrange
        $this->env['TEMPORAL_CODEC_ENDPOINT'] = 'https://codec.example.com';
        $this->env['TEMPORAL_CODEC_AUTH'] = 'Bearer token123';

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigEnv::fromEnv($this->env);
    }

    #[\Testo\Test]
    public function testDoesNotThrowExceptionWhenNoCodecVarsAreSet(): void
    {
        // Arrange
        $this->env['TEMPORAL_ADDRESS'] = 'localhost:7233';

        // Act
        $config = ConfigEnv::fromEnv($this->env);

        // Assert
        \Testo\Assert::null($config->profile->codecConfig);
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->env = [];
    }
}
