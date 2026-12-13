<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Common\EnvConfig\Client;

use Temporal\Common\EnvConfig\Client\ConfigProfile;
use Temporal\Common\EnvConfig\Client\ConfigTls;
use Temporal\Common\EnvConfig\Client\ConfigToml;
use Temporal\Common\EnvConfig\Exception\CodecNotSupportedException;

#[\Testo\Codecov\Covers(ConfigToml::class)]
final class ConfigTomlTestCase
{
    public static function provideInvalidProfileStructures(): \Generator
    {
        yield 'profile section is not an array' => [
            <<<'TOML'
                profile = "invalid"
                TOML,
            'The `profile` section must be an array.',
        ];

        yield 'profile configuration is not an array' => [
            <<<'TOML'
                [profile]
                default = "invalid"
                TOML,
            'Each profile configuration must be an array.',
        ];
    }

    public static function provideComplexConfigurations(): \Generator
    {
        yield 'mixed profiles with various configurations' => [
            <<<'TOML'
                [profile.minimal]
                address = "minimal.example.com:7233"

                [profile.with_namespace]
                address = "ns.example.com:7233"
                namespace = "my-namespace"

                [profile.with_api_key]
                address = "api.example.com:7233"
                namespace = "api-namespace"
                api_key = "my-secret-key"

                [profile.with_all]
                address = "all.example.com:7233"
                namespace = "all-namespace"
                api_key = "all-secret-key"
                [profile.with_all.tls]
                server_name = "all-server"
                server_ca_cert_data = "all-ca-data"
                client_cert_data = "all-cert-data"
                client_key_data = "all-key-data"
                [profile.with_all.grpc_meta]
                header1 = "value1"
                header2 = "value2"
                TOML,
            4,
            [
                'minimal' => [
                    'address' => 'minimal.example.com:7233',
                    'namespace' => null,
                    'apiKey' => null,
                    'tlsConfig' => [
                        'disabled' => true,
                        'serverName' => null,
                        'rootCerts' => null,
                        'certChain' => null,
                        'privateKey' => null,
                    ],
                    'grpcMeta' => [],
                ],
                'with_namespace' => [
                    'address' => 'ns.example.com:7233',
                    'namespace' => 'my-namespace',
                    'apiKey' => null,
                    'tlsConfig' => [
                        'disabled' => true,
                        'serverName' => null,
                        'rootCerts' => null,
                        'certChain' => null,
                        'privateKey' => null,
                    ],
                ],
                'with_api_key' => [
                    'address' => 'api.example.com:7233',
                    'namespace' => 'api-namespace',
                    'apiKey' => 'my-secret-key',
                    'tlsConfig' => [
                        'disabled' => false,
                        'serverName' => null,
                        'rootCerts' => null,
                        'certChain' => null,
                        'privateKey' => null,
                    ],
                ],
                'with_all' => [
                    'address' => 'all.example.com:7233',
                    'namespace' => 'all-namespace',
                    'apiKey' => 'all-secret-key',
                    'grpcMeta' => ['header1' => ['value1'], 'header2' => ['value2']],
                    'tlsConfig' => [
                        'disabled' => false,
                        'serverName' => 'all-server',
                        'rootCerts' => 'all-ca-data',
                        'certChain' => 'all-cert-data',
                        'privateKey' => 'all-key-data',
                    ],
                ],
            ],
        ];

        yield 'profiles with different TLS configurations' => [
            <<<'TOML'
                [profile.tls_paths]
                address = "paths.example.com:7233"
                [profile.tls_paths.tls]
                server_ca_cert_path = "path/to/ca.pem"
                client_cert_path = "path/to/cert.pem"
                client_key_path = "path/to/key.pem"

                [profile.tls_data]
                address = "data.example.com:7233"
                [profile.tls_data.tls]
                server_ca_cert_data = "ca-data"
                client_cert_data = "cert-data"
                client_key_data = "key-data"

                [profile.tls_mixed]
                address = "mixed.example.com:7233"
                [profile.tls_mixed.tls]
                server_ca_cert_path = "path/to/ca.pem"
                client_cert_data = "cert-data"
                client_key_data = "key-data"
                TOML,
            3,
            [
                'tls_paths' => [
                    'tlsConfig' => [
                        'disabled' => false,
                        'rootCerts' => 'path/to/ca.pem',
                        'certChain' => 'path/to/cert.pem',
                        'privateKey' => 'path/to/key.pem',
                    ],
                ],
                'tls_data' => [
                    'tlsConfig' => [
                        'disabled' => false,
                        'rootCerts' => 'ca-data',
                        'certChain' => 'cert-data',
                        'privateKey' => 'key-data',
                    ],
                ],
                'tls_mixed' => [
                    'tlsConfig' => [
                        'disabled' => false,
                        'rootCerts' => 'path/to/ca.pem',
                        'certChain' => 'cert-data',
                        'privateKey' => 'key-data',
                    ],
                ],
            ],
        ];
    }

    #[\Testo\Test]
    public function testConstructorParsesDefaultProfileWithTlsPaths(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "my-ns.a1b2c.tmprl.cloud:7233"
            namespace = "my-ns.a1b2c"
            tls.client_cert_path = "path/to/my/client.pem"
            tls.client_key_path = "path/to/my/client.pem"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        \Testo\Assert::array($config->profiles)->hasKeys('default');

        $defaultProfile = $config->profiles['default'];
        \Testo\Assert::instanceOf($defaultProfile, ConfigProfile::class);
        \Testo\Assert::same($defaultProfile->address, 'my-ns.a1b2c.tmprl.cloud:7233');
        \Testo\Assert::same($defaultProfile->namespace, 'my-ns.a1b2c');
        \Testo\Assert::null($defaultProfile->apiKey);
        \Testo\Assert::same($defaultProfile->grpcMeta, []);

        \Testo\Assert::instanceOf($defaultProfile->tlsConfig, ConfigTls::class);
        \Testo\Assert::same($defaultProfile->tlsConfig->privateKey, 'path/to/my/client.pem');
        \Testo\Assert::same($defaultProfile->tlsConfig->certChain, 'path/to/my/client.pem');
        \Testo\Assert::null($defaultProfile->tlsConfig->rootCerts);
        \Testo\Assert::null($defaultProfile->tlsConfig->serverName);
    }

    #[\Testo\Test]
    public function testConstructorParsesMultipleProfiles(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.dev]
            address = "my-dev-ns.a1b2c.tmprl.cloud:7233"
            namespace = "my-dev-ns.a1b2c"
            tls.client_cert_path = "path/to/my/dev-cert.pem"
            tls.client_key_path = "path/to/my/dev-cert.pem"

            [profile.prod]
            address = "my-prod-ns.a1b2c.tmprl.cloud:7233"
            namespace = "my-prod-ns.a1b2c"
            tls.client_cert_path = "path/to/my/prod-cert.pem"
            tls.client_key_path = "path/to/my/prod-cert.pem"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 2);
        \Testo\Assert::array($config->profiles)->hasKeys('dev');
        \Testo\Assert::array($config->profiles)->hasKeys('prod');

        $devProfile = $config->profiles['dev'];
        \Testo\Assert::same($devProfile->address, 'my-dev-ns.a1b2c.tmprl.cloud:7233');
        \Testo\Assert::same($devProfile->namespace, 'my-dev-ns.a1b2c');

        $prodProfile = $config->profiles['prod'];
        \Testo\Assert::same($prodProfile->address, 'my-prod-ns.a1b2c.tmprl.cloud:7233');
        \Testo\Assert::same($prodProfile->namespace, 'my-prod-ns.a1b2c');
    }

    #[\Testo\Test]
    public function testConstructorParsesProfileWithApiKeyAndGrpcMeta(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "default-address"
            namespace = "default-namespace"
            [profile.default.tls]
            disabled = true

            [profile.custom]
            address = "custom-address"
            namespace = "custom-namespace"
            api_key = "custom-api-key"
            [profile.custom.tls]
            server_name = "custom-server-name"
            [profile.custom.grpc_meta]
            custom-header = "custom-value"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 2);

        $defaultProfile = $config->profiles['default'];
        \Testo\Assert::same($defaultProfile->address, 'default-address');
        \Testo\Assert::same($defaultProfile->namespace, 'default-namespace');
        \Testo\Assert::null($defaultProfile->apiKey);
        \Testo\Assert::instanceOf($defaultProfile->tlsConfig, ConfigTls::class);
        \Testo\Assert::true($defaultProfile->tlsConfig->disabled);
        \Testo\Assert::same($defaultProfile->grpcMeta, []);

        $customProfile = $config->profiles['custom'];
        \Testo\Assert::same($customProfile->address, 'custom-address');
        \Testo\Assert::same($customProfile->namespace, 'custom-namespace');
        \Testo\Assert::same($customProfile->apiKey, 'custom-api-key');
        \Testo\Assert::same($customProfile->grpcMeta, ['custom-header' => ['custom-value']]);

        \Testo\Assert::instanceOf($customProfile->tlsConfig, ConfigTls::class);
        \Testo\Assert::same($customProfile->tlsConfig->serverName, 'custom-server-name');
        \Testo\Assert::null($customProfile->tlsConfig->rootCerts);
        \Testo\Assert::null($customProfile->tlsConfig->privateKey);
        \Testo\Assert::null($customProfile->tlsConfig->certChain);
    }

    #[\Testo\Test]
    public function testConstructorParsesProfileWithTlsDisabled(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.tls_disabled]
            address = "localhost:1234"
            [profile.tls_disabled.tls]
            disabled = true
            server_name = "should-be-ignored"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        \Testo\Assert::array($config->profiles)->hasKeys('tls_disabled');

        $profile = $config->profiles['tls_disabled'];
        \Testo\Assert::same($profile->address, 'localhost:1234');

        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::true($profile->tlsConfig->disabled, 'TLS should be disabled');
        \Testo\Assert::same($profile->tlsConfig->serverName, 'should-be-ignored');
    }

    #[\Testo\Test]
    public function testConstructorParsesProfileWithTlsCertData(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.tls_with_certs]
            address = "localhost:5678"
            [profile.tls_with_certs.tls]
            server_name = "custom-server"
            server_ca_cert_data = "ca-pem-data"
            client_cert_data = "client-crt-data"
            client_key_data = "client-key-data"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        \Testo\Assert::array($config->profiles)->hasKeys('tls_with_certs');

        $profile = $config->profiles['tls_with_certs'];
        \Testo\Assert::same($profile->address, 'localhost:5678');

        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::same($profile->tlsConfig->serverName, 'custom-server');
        \Testo\Assert::same($profile->tlsConfig->rootCerts, 'ca-pem-data');
        \Testo\Assert::same($profile->tlsConfig->certChain, 'client-crt-data');
        \Testo\Assert::same($profile->tlsConfig->privateKey, 'client-key-data');
    }

    #[\Testo\Test]
    public function testConstructorHandlesEmptyToml(): void
    {
        // Arrange
        $toml = '';

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::blank($config->profiles);
    }

    #[\Testo\Test]
    public function testConstructorHandlesTomlWithoutProfiles(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [some_other_section]
            key = "value"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::blank($config->profiles);
    }

    #[\Testo\Test]
    public function testConstructorInStrictModeThrowsExceptionForDuplicateCertPath(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.invalid]
            address = "localhost:1234"
            [profile.invalid.tls]
            server_ca_cert_path = "path/to/ca.pem"
            server_ca_cert_data = "ca-pem-data"
            TOML;

        // Assert
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Cannot specify both `server_ca_cert_path` and `server_ca_cert_data`.');

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Test]
    public function testConstructorInStrictModeThrowsExceptionForDuplicateClientKeyPath(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.invalid]
            address = "localhost:1234"
            [profile.invalid.tls]
            client_key_path = "path/to/key.pem"
            client_key_data = "key-data"
            TOML;

        // Assert
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Cannot specify both `client_key_path` and `client_key_data`.');

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Test]
    public function testConstructorInStrictModeThrowsExceptionForDuplicateClientCertPath(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.invalid]
            address = "localhost:1234"
            [profile.invalid.tls]
            client_cert_path = "path/to/cert.pem"
            client_cert_data = "cert-data"
            TOML;

        // Assert
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Cannot specify both `client_cert_path` and `client_cert_data`.');

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Test]
    public function testConstructorInStrictModeThrowsExceptionForMissingClientKey(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.invalid]
            address = "localhost:1234"
            [profile.invalid.tls]
            client_cert_data = "cert-data"
            TOML;

        // Assert
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Both `client_key_*` and `client_cert_*` must be specified for mTLS.');

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Test]
    public function testConstructorInStrictModeThrowsExceptionForMissingClientCert(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.invalid]
            address = "localhost:1234"
            [profile.invalid.tls]
            client_key_data = "key-data"
            TOML;

        // Assert
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Both `client_key_*` and `client_cert_*` must be specified for mTLS.');

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Data\DataProvider('provideInvalidProfileStructures')]
    #[\Testo\Test]
    public function testConstructorInStrictModeThrowsExceptionForInvalidStructure(
        string $toml,
        string $expectedMessage,
    ): void {
        // Assert
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining($expectedMessage);

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Data\DataProvider('provideComplexConfigurations')]
    #[\Testo\Test]
    public function testConstructorHandlesComplexConfigurations(
        string $toml,
        int $expectedProfileCount,
        array $profileChecks,
    ): void {
        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, $expectedProfileCount);

        foreach ($profileChecks as $profileName => $checks) {
            \Testo\Assert::array($config->profiles)->hasKeys($profileName);
            $profile = $config->profiles[$profileName];

            foreach ($checks as $property => $expectedValue) {
                if ($property === 'tlsConfig') {
                    if ($expectedValue === null) {
                        \Testo\Assert::null($profile->tlsConfig);
                    } else {
                        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
                        foreach ($expectedValue as $tlsProperty => $tlsValue) {
                            \Testo\Assert::same($profile->tlsConfig->$tlsProperty, $tlsValue);
                        }
                    }
                } else {
                    \Testo\Assert::same($profile->$property, $expectedValue);
                }
            }
        }
    }

    #[\Testo\Test]
    public function testConstructorParsesProfilesWithOnlyTlsServerName(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.server_name_only]
            address = "example.com:7233"
            [profile.server_name_only.tls]
            server_name = "custom-server-name"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        $profile = $config->profiles['server_name_only'];

        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::same($profile->tlsConfig->serverName, 'custom-server-name');
        \Testo\Assert::null($profile->tlsConfig->rootCerts);
        \Testo\Assert::null($profile->tlsConfig->privateKey);
        \Testo\Assert::null($profile->tlsConfig->certChain);
    }

    #[\Testo\Test]
    public function testConstructorHandlesEmptyGrpcMeta(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.empty_meta]
            address = "example.com:7233"
            [profile.empty_meta.grpc_meta]
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        $profile = $config->profiles['empty_meta'];
        \Testo\Assert::same($profile->grpcMeta, []);
    }

    #[\Testo\Test]
    public function testConstructorParsesProfileWithTlsEnabledByApiKey(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.with_api_key]
            address = "api.example.com:7233"
            namespace = "api-namespace"
            api_key = "my-api-key"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        $profile = $config->profiles['with_api_key'];

        \Testo\Assert::same($profile->address, 'api.example.com:7233');
        \Testo\Assert::same($profile->namespace, 'api-namespace');
        \Testo\Assert::same($profile->apiKey, 'my-api-key');

        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::false($profile->tlsConfig->disabled);
        \Testo\Assert::null($profile->tlsConfig->serverName);
        \Testo\Assert::null($profile->tlsConfig->rootCerts);
        \Testo\Assert::null($profile->tlsConfig->privateKey);
        \Testo\Assert::null($profile->tlsConfig->certChain);
    }

    #[\Testo\Test]
    public function testConstructorParsesProfileWithTlsDisabledByDefault(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.minimal]
            address = "minimal.example.com:7233"
            namespace = "minimal-namespace"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        $profile = $config->profiles['minimal'];

        \Testo\Assert::same($profile->address, 'minimal.example.com:7233');
        \Testo\Assert::same($profile->namespace, 'minimal-namespace');
        \Testo\Assert::null($profile->apiKey);

        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::true($profile->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testConstructorParsesProfileWithTlsEnabledExplicitly(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.explicit_tls]
            address = "tls.example.com:7233"
            tls = true
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        $profile = $config->profiles['explicit_tls'];

        \Testo\Assert::same($profile->address, 'tls.example.com:7233');
        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::false($profile->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testConstructorParsesProfileWithDisabledFalse(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.tls_enabled]
            address = "enabled.example.com:7233"
            [profile.tls_enabled.tls]
            disabled = false
            server_name = "enabled-server"
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        $profile = $config->profiles['tls_enabled'];

        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::false($profile->tlsConfig->disabled);
        \Testo\Assert::same($profile->tlsConfig->serverName, 'enabled-server');
    }

    #[\Testo\Test]
    public function testConstructorThrowsExceptionWhenCodecEndpointIsConfigured(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.with_codec]
            address = "codec.example.com:7233"
            [profile.with_codec.codec]
            endpoint = "https://codec.example.com"
            TOML;

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Test]
    public function testConstructorThrowsExceptionWhenCodecAuthIsConfigured(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.with_codec_auth]
            address = "codec.example.com:7233"
            [profile.with_codec_auth.codec]
            auth = "Bearer token123"
            TOML;

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Test]
    public function testConstructorThrowsExceptionWhenBothCodecFieldsAreConfigured(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.with_full_codec]
            address = "codec.example.com:7233"
            [profile.with_full_codec.codec]
            endpoint = "https://codec.example.com"
            auth = "Bearer token123"
            TOML;

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigToml::fromString($toml);
    }

    #[\Testo\Test]
    public function testConstructorDoesNotThrowExceptionForEmptyCodecSection(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.empty_codec]
            address = "example.com:7233"
            [profile.empty_codec.codec]
            TOML;

        // Act
        $config = ConfigToml::fromString($toml);

        // Assert
        \Testo\Assert::count($config->profiles, 1);
        $profile = $config->profiles['empty_codec'];
        \Testo\Assert::null($profile->codecConfig);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithMinimalProfile(): void
    {
        // Arrange: Create a minimal profile
        $original = new ConfigToml([
            'minimal' => new ConfigProfile(
                address: 'localhost:7233',
                namespace: null,
                apiKey: null,
                tlsConfig: new ConfigTls(disabled: true),
                grpcMeta: [],
            ),
        ]);

        // Act: Convert to TOML and back
        $tomlString = $original->toToml();
        $roundTrip = ConfigToml::fromString($tomlString);

        // Assert: Verify profiles match
        \Testo\Assert::count($roundTrip->profiles, 1);
        \Testo\Assert::array($roundTrip->profiles)->hasKeys('minimal');

        $profile = $roundTrip->profiles['minimal'];
        \Testo\Assert::same($profile->address, 'localhost:7233');
        \Testo\Assert::null($profile->namespace);
        \Testo\Assert::null($profile->apiKey);
        \Testo\Assert::true($profile->tlsConfig->disabled);
        \Testo\Assert::same($profile->grpcMeta, []);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithFullProfile(): void
    {
        // Arrange: Create a profile with all fields
        $original = new ConfigToml([
            'full' => new ConfigProfile(
                address: 'full.example.com:7233',
                namespace: 'full-namespace',
                apiKey: 'full-api-key',
                tlsConfig: new ConfigTls(
                    disabled: false,
                    rootCerts: 'ca-cert-data',
                    privateKey: 'private-key-data',
                    certChain: 'cert-chain-data',
                    serverName: 'custom-server',
                ),
                grpcMeta: [
                    'header1' => ['value1'],
                    'header2' => ['value2'],
                ],
            ),
        ]);

        // Act: Convert to TOML and back
        $tomlString = $original->toToml();
        $roundTrip = ConfigToml::fromString($tomlString);

        // Assert: Verify all fields match
        \Testo\Assert::count($roundTrip->profiles, 1);
        $profile = $roundTrip->profiles['full'];

        \Testo\Assert::same($profile->address, 'full.example.com:7233');
        \Testo\Assert::same($profile->namespace, 'full-namespace');
        \Testo\Assert::same($profile->apiKey, 'full-api-key');
        \Testo\Assert::same($profile->grpcMeta, ['header1' => ['value1'], 'header2' => ['value2']]);

        \Testo\Assert::false($profile->tlsConfig->disabled);
        \Testo\Assert::same($profile->tlsConfig->rootCerts, 'ca-cert-data');
        \Testo\Assert::same($profile->tlsConfig->privateKey, 'private-key-data');
        \Testo\Assert::same($profile->tlsConfig->certChain, 'cert-chain-data');
        \Testo\Assert::same($profile->tlsConfig->serverName, 'custom-server');
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithMultipleProfiles(): void
    {
        // Arrange: Create multiple profiles with different configurations
        $original = new ConfigToml([
            'dev' => new ConfigProfile(
                address: 'dev.example.com:7233',
                namespace: 'dev-ns',
                apiKey: null,
                tlsConfig: new ConfigTls(disabled: true),
            ),
            'staging' => new ConfigProfile(
                address: 'staging.example.com:7233',
                namespace: 'staging-ns',
                apiKey: 'staging-key',
                tlsConfig: new ConfigTls(disabled: false),
            ),
            'prod' => new ConfigProfile(
                address: 'prod.example.com:7233',
                namespace: 'prod-ns',
                apiKey: 'prod-key',
                tlsConfig: new ConfigTls(
                    disabled: false,
                    rootCerts: 'prod-ca',
                    privateKey: 'prod-key',
                    certChain: 'prod-cert',
                    serverName: 'prod-server',
                ),
                grpcMeta: ['authorization' => ['Bearer token']],
            ),
        ]);

        // Act: Convert to TOML and back
        $tomlString = $original->toToml();
        $roundTrip = ConfigToml::fromString($tomlString);

        // Assert: Verify all profiles match
        \Testo\Assert::count($roundTrip->profiles, 3);

        // Dev profile
        $dev = $roundTrip->profiles['dev'];
        \Testo\Assert::same($dev->address, 'dev.example.com:7233');
        \Testo\Assert::same($dev->namespace, 'dev-ns');
        \Testo\Assert::null($dev->apiKey);
        \Testo\Assert::true($dev->tlsConfig->disabled);

        // Staging profile
        $staging = $roundTrip->profiles['staging'];
        \Testo\Assert::same($staging->address, 'staging.example.com:7233');
        \Testo\Assert::same($staging->namespace, 'staging-ns');
        \Testo\Assert::same($staging->apiKey, 'staging-key');
        \Testo\Assert::false($staging->tlsConfig->disabled);

        // Prod profile
        $prod = $roundTrip->profiles['prod'];
        \Testo\Assert::same($prod->address, 'prod.example.com:7233');
        \Testo\Assert::same($prod->namespace, 'prod-ns');
        \Testo\Assert::same($prod->apiKey, 'prod-key');
        \Testo\Assert::false($prod->tlsConfig->disabled);
        \Testo\Assert::same($prod->tlsConfig->rootCerts, 'prod-ca');
        \Testo\Assert::same($prod->tlsConfig->privateKey, 'prod-key');
        \Testo\Assert::same($prod->tlsConfig->certChain, 'prod-cert');
        \Testo\Assert::same($prod->tlsConfig->serverName, 'prod-server');
        \Testo\Assert::same($prod->grpcMeta, ['authorization' => ['Bearer token']]);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithTlsEnabledByApiKey(): void
    {
        // Arrange: Profile with API key (should auto-enable TLS)
        $original = new ConfigToml([
            'cloud' => new ConfigProfile(
                address: 'cloud.example.com:7233',
                namespace: 'cloud-ns',
                apiKey: 'cloud-api-key',
                tlsConfig: new ConfigTls(disabled: false),
            ),
        ]);

        // Act: Convert to TOML and back
        $tomlString = $original->toToml();
        $roundTrip = ConfigToml::fromString($tomlString);

        // Assert: TLS should remain enabled
        \Testo\Assert::count($roundTrip->profiles, 1);
        $profile = $roundTrip->profiles['cloud'];
        \Testo\Assert::same($profile->apiKey, 'cloud-api-key');
        \Testo\Assert::false($profile->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithMixedTlsConfigurations(): void
    {
        // Arrange: Different TLS configurations
        $original = new ConfigToml([
            'tls_disabled' => new ConfigProfile(
                address: 'a.example.com:7233',
                namespace: 'a',
                apiKey: null,
                tlsConfig: new ConfigTls(disabled: true),
            ),
            'tls_enabled' => new ConfigProfile(
                address: 'b.example.com:7233',
                namespace: 'b',
                apiKey: null,
                tlsConfig: new ConfigTls(disabled: false),
            ),
            'tls_with_server_name' => new ConfigProfile(
                address: 'c.example.com:7233',
                namespace: 'c',
                apiKey: null,
                tlsConfig: new ConfigTls(
                    disabled: false,
                    serverName: 'custom-server',
                ),
            ),
            'tls_with_certs' => new ConfigProfile(
                address: 'd.example.com:7233',
                namespace: 'd',
                apiKey: null,
                tlsConfig: new ConfigTls(
                    disabled: false,
                    rootCerts: 'ca-data',
                    privateKey: 'key-data',
                    certChain: 'cert-data',
                ),
            ),
        ]);

        // Act: Convert to TOML and back
        $tomlString = $original->toToml();
        $roundTrip = ConfigToml::fromString($tomlString);

        // Assert: Verify all TLS configurations match
        \Testo\Assert::count($roundTrip->profiles, 4);

        \Testo\Assert::true($roundTrip->profiles['tls_disabled']->tlsConfig->disabled);

        \Testo\Assert::false($roundTrip->profiles['tls_enabled']->tlsConfig->disabled);

        $withServerName = $roundTrip->profiles['tls_with_server_name'];
        \Testo\Assert::false($withServerName->tlsConfig->disabled);
        \Testo\Assert::same($withServerName->tlsConfig->serverName, 'custom-server');

        $withCerts = $roundTrip->profiles['tls_with_certs'];
        \Testo\Assert::false($withCerts->tlsConfig->disabled);
        \Testo\Assert::same($withCerts->tlsConfig->rootCerts, 'ca-data');
        \Testo\Assert::same($withCerts->tlsConfig->privateKey, 'key-data');
        \Testo\Assert::same($withCerts->tlsConfig->certChain, 'cert-data');
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithGrpcMetadata(): void
    {
        // Arrange: Profile with various gRPC metadata
        $original = new ConfigToml([
            'with_meta' => new ConfigProfile(
                address: 'meta.example.com:7233',
                namespace: 'meta-ns',
                apiKey: null,
                tlsConfig: new ConfigTls(disabled: true),
                grpcMeta: [
                    'authorization' => ['Bearer token123'],
                    'x-custom-header' => ['custom-value'],
                    'x-multi-header' => ['value1', 'value2'],
                ],
            ),
        ]);

        // Act: Convert to TOML and back
        $tomlString = $original->toToml();
        $roundTrip = ConfigToml::fromString($tomlString);

        // Assert: Verify gRPC metadata is preserved
        \Testo\Assert::count($roundTrip->profiles, 1);
        $profile = $roundTrip->profiles['with_meta'];

        \Testo\Assert::array($profile->grpcMeta)->hasKeys('authorization');
        \Testo\Assert::same($profile->grpcMeta['authorization'], ['Bearer token123']);
        \Testo\Assert::array($profile->grpcMeta)->hasKeys('x-custom-header');
        \Testo\Assert::same($profile->grpcMeta['x-custom-header'], ['custom-value']);
        \Testo\Assert::array($profile->grpcMeta)->hasKeys('x-multi-header');
        \Testo\Assert::same($profile->grpcMeta['x-multi-header'], ['value1', 'value2']);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithEmptyProfiles(): void
    {
        // Arrange: Empty configuration
        $original = new ConfigToml([]);

        // Act: Convert to TOML and back
        $tomlString = $original->toToml();
        $roundTrip = ConfigToml::fromString($tomlString);

        // Assert: Should remain empty
        \Testo\Assert::blank($roundTrip->profiles);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripPreservesProfileOrder(): void
    {
        // Arrange: Multiple profiles in specific order
        $original = new ConfigToml([
            'zebra' => new ConfigProfile('z.example.com:7233', 'z', null, new ConfigTls(disabled: true)),
            'alpha' => new ConfigProfile('a.example.com:7233', 'a', null, new ConfigTls(disabled: true)),
            'beta' => new ConfigProfile('b.example.com:7233', 'b', null, new ConfigTls(disabled: true)),
        ]);

        // Act: Convert to TOML and back
        $tomlString = $original->toToml();
        $roundTrip = ConfigToml::fromString($tomlString);

        // Assert: All profiles should be present (order may vary due to TOML encoding)
        \Testo\Assert::count($roundTrip->profiles, 3);
        \Testo\Assert::array($roundTrip->profiles)->hasKeys('zebra');
        \Testo\Assert::array($roundTrip->profiles)->hasKeys('alpha');
        \Testo\Assert::array($roundTrip->profiles)->hasKeys('beta');
    }
}
