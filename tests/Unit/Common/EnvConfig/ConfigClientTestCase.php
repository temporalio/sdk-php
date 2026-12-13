<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Common\EnvConfig;

use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClient;
use Temporal\Common\EnvConfig\Client\ConfigProfile;
use Temporal\Common\EnvConfig\Client\ConfigTls;
use Temporal\Common\EnvConfig\ConfigClient;
use Temporal\Common\EnvConfig\Exception\CodecNotSupportedException;
use Temporal\Common\EnvConfig\Exception\DuplicateProfileException;
use Temporal\Common\EnvConfig\Exception\InvalidConfigException;
use Temporal\Common\EnvConfig\Exception\ProfileNotFoundException;

#[\Testo\Codecov\Covers(ConfigClient::class)]
#[\Testo\Codecov\Covers(ConfigProfile::class)]
final class ConfigClientTestCase
{
    private array $env;

    public static function provideCaseInsensitiveProfileNames(): \Generator
    {
        yield 'exact match' => ['default', 'default'];
        yield 'uppercase access' => ['default', 'DEFAULT'];
        yield 'mixed case access' => ['production', 'PrOdUcTiOn'];
        yield 'lowercase access' => ['Production', 'production'];
    }

    #[\Testo\Test]
    public function testLoadFromFileWithValidTomlContent(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            namespace = "default"

            [profile.production]
            address = "prod.temporal.io:7233"
            namespace = "production"
            TOML;

        // Act
        $config = ConfigClient::loadFromToml($toml);

        // Assert
        \Testo\Assert::true($config->hasProfile('default'));
        \Testo\Assert::true($config->hasProfile('production'));

        $defaultProfile = $config->getProfile('default');
        \Testo\Assert::same($defaultProfile->address, '127.0.0.1:7233');
        \Testo\Assert::same($defaultProfile->namespace, 'default');

        $prodProfile = $config->getProfile('production');
        \Testo\Assert::same($prodProfile->address, 'prod.temporal.io:7233');
        \Testo\Assert::same($prodProfile->namespace, 'production');
    }

    #[\Testo\Test]
    public function testLoadFromFileThrowsExceptionForInvalidToml(): void
    {
        // Arrange
        $invalidToml = <<<'TOML'
            [profile.invalid
            address = missing_quote
            TOML;

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(InvalidConfigException::class)->withMessageContaining('Invalid TOML configuration');

        // Act
        ConfigClient::loadFromToml($invalidToml);
    }

    #[\Testo\Test]
    public function testLoadFromEnvWithSystemEnvProvider(): void
    {
        // Arrange
        $this->env['TEMPORAL_ADDRESS'] = 'localhost:7233';
        $this->env['TEMPORAL_NAMESPACE'] = 'test-namespace';
        $this->env['TEMPORAL_API_KEY'] = 'test-key';

        // Act
        $profile = ConfigClient::loadFromEnv($this->env);

        // Assert
        \Testo\Assert::instanceOf($profile, ConfigProfile::class);
        \Testo\Assert::same($profile->address, 'localhost:7233');
        \Testo\Assert::same($profile->namespace, 'test-namespace');
        \Testo\Assert::same($profile->apiKey, 'test-key');
    }

    #[\Testo\Test]
    public function testLoadFromEnvWithEmptyEnvironment(): void
    {
        // Act
        $profile = ConfigClient::loadFromEnv($this->env);

        // Assert
        \Testo\Assert::instanceOf($profile, ConfigProfile::class);
        \Testo\Assert::null($profile->address);
        \Testo\Assert::null($profile->namespace);
        \Testo\Assert::null($profile->apiKey);
    }

    #[\Testo\Test]
    public function testLoadFromFileOnly(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            namespace = "default"
            TOML;

        // Act
        $profile = ConfigClient::load(
            profileName: 'default',
            configFile: $toml,
        );

        // Assert
        \Testo\Assert::instanceOf($profile, ConfigProfile::class);
        \Testo\Assert::same($profile->address, '127.0.0.1:7233');
        \Testo\Assert::same($profile->namespace, 'default');
    }

    #[\Testo\Test]
    public function testLoadWithEnvOverrides(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            namespace = "default"
            TOML;

        $this->env['TEMPORAL_ADDRESS'] = 'override.temporal.io:7233';
        $this->env['TEMPORAL_NAMESPACE'] = 'override-namespace';

        // Act
        $profile = ConfigClient::load(
            profileName: 'default',
            configFile: $toml,
            env: $this->env,
        );

        // Assert
        \Testo\Assert::instanceOf($profile, ConfigProfile::class);
        \Testo\Assert::same($profile->address, 'override.temporal.io:7233');
        \Testo\Assert::same($profile->namespace, 'override-namespace');
    }

    #[\Testo\Test]
    public function testLoadUsesTemporalProfileEnvVar(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"

            [profile.production]
            address = "prod.temporal.io:7233"
            TOML;

        $this->env['TEMPORAL_PROFILE'] = 'production';

        // Act
        $profile = ConfigClient::load(
            profileName: null,
            configFile: $toml,
            env: $this->env,
        );

        // Assert
        \Testo\Assert::instanceOf($profile, ConfigProfile::class);
        \Testo\Assert::same($profile->address, 'prod.temporal.io:7233');
    }

    #[\Testo\Test]
    public function testLoadDefaultsToDefaultProfile(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            TOML;

        // Act
        $profile = ConfigClient::load(
            profileName: null,
            configFile: $toml,
            env: $this->env,
        );

        // Assert
        \Testo\Assert::instanceOf($profile, ConfigProfile::class);
        \Testo\Assert::same($profile->address, '127.0.0.1:7233');
    }

    #[\Testo\Test]
    public function testLoadThrowsExceptionWhenProfileNotFound(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            TOML;

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(ProfileNotFoundException::class)->withMessageContaining("Profile 'production' not found");

        // Act
        ConfigClient::load(
            profileName: 'production',
            configFile: $toml,
        );
    }

    #[\Testo\Test]
    public function testLoadReturnsEmptyProfileWhenDefaultNotFoundAndNotExplicitlyRequested(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.production]
            address = "prod.temporal.io:7233"
            TOML;

        // Act - No profile name specified, no TEMPORAL_PROFILE env var, and no 'default' profile in TOML
        $profile = ConfigClient::load(
            profileName: null,
            configFile: $toml,
            env: $this->env,
        );

        // Assert - Returns empty profile instead of throwing exception (matches Rust behavior)
        \Testo\Assert::instanceOf($profile, ConfigProfile::class);
        \Testo\Assert::null($profile->address);
        \Testo\Assert::null($profile->namespace);
        \Testo\Assert::null($profile->apiKey);
    }

    #[\Testo\Test]
    public function testLoadThrowsExceptionWhenDefaultProfileExplicitlyRequestedButNotFound(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.production]
            address = "prod.temporal.io:7233"
            TOML;

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(ProfileNotFoundException::class)->withMessageContaining("Profile 'default' not found");

        // Act - Explicitly requesting 'default' profile that doesn't exist
        ConfigClient::load(
            profileName: 'default',
            configFile: $toml,
            env: $this->env,
        );
    }

    #[\Testo\Test]
    public function testLoadThrowsExceptionWhenProfileRequestedViaEnvVarButNotFound(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            TOML;

        $this->env['TEMPORAL_PROFILE'] = 'staging';

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(ProfileNotFoundException::class)->withMessageContaining("Profile 'staging' not found");

        // Act - Profile requested via TEMPORAL_PROFILE env var but doesn't exist
        ConfigClient::load(
            profileName: null,
            configFile: $toml,
            env: $this->env,
        );
    }

    #[\Testo\Test]
    public function testLoadFromEnvOnlyWhenNoFileProvided(): void
    {
        // Arrange
        $this->env['TEMPORAL_ADDRESS'] = 'env.temporal.io:7233';
        $this->env['TEMPORAL_NAMESPACE'] = 'env-namespace';

        // Act
        $profile = ConfigClient::load(
            profileName: 'default',
            configFile: null,
            env: $this->env,
        );

        // Assert
        \Testo\Assert::instanceOf($profile, ConfigProfile::class);
        \Testo\Assert::same($profile->address, 'env.temporal.io:7233');
        \Testo\Assert::same($profile->namespace, 'env-namespace');
    }

    #[\Testo\Data\DataProvider('provideCaseInsensitiveProfileNames')]
    #[\Testo\Test]
    public function testGetProfileIsCaseInsensitive(string $storeName, string $accessName): void
    {
        // Arrange
        $toml = "[profile.{$storeName}]\naddress = \"127.0.0.1:7233\"";
        $config = ConfigClient::loadFromToml($toml);

        // Act
        $profile = $config->getProfile($accessName);

        // Assert
        \Testo\Assert::same($profile->address, '127.0.0.1:7233');
    }

    #[\Testo\Data\DataProvider('provideCaseInsensitiveProfileNames')]
    #[\Testo\Test]
    public function testHasProfileIsCaseInsensitive(string $storeName, string $accessName): void
    {
        // Arrange
        $toml = "[profile.{$storeName}]\naddress = \"127.0.0.1:7233\"";
        $config = ConfigClient::loadFromToml($toml);

        // Act & Assert
        \Testo\Assert::true($config->hasProfile($accessName));
    }

    #[\Testo\Test]
    public function testGetProfileThrowsExceptionWhenNotFound(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            TOML;
        $config = ConfigClient::loadFromToml($toml);

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(ProfileNotFoundException::class)->withMessageContaining("Profile 'nonexistent' not found");

        // Act
        $config->getProfile('nonexistent');
    }

    #[\Testo\Test]
    public function testHasProfileReturnsFalseWhenNotFound(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            TOML;
        $config = ConfigClient::loadFromToml($toml);

        // Act & Assert
        \Testo\Assert::false($config->hasProfile('nonexistent'));
    }

    #[\Testo\Test]
    public function testDuplicateCaseInsensitiveProfileNamesThrowException(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"

            [profile.Default]
            address = "other.temporal.io:7233"
            TOML;

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(DuplicateProfileException::class)->withMessageContaining("Duplicate profile name (case-insensitive): 'Default' conflicts with existing 'default'");

        // Act
        ConfigClient::loadFromToml($toml);
    }

    #[\Testo\Test]
    public function testToServiceClientWithoutTls(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test',
            apiKey: null,
            tlsConfig: new ConfigTls(disabled: true),
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testToServiceClientWithTls(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test',
            apiKey: null,
            tlsConfig: new ConfigTls(
                disabled: false,
                rootCerts: null,
                privateKey: null,
                certChain: null,
                serverName: 'temporal.example.com',
            ),
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testToServiceClientWithApiKey(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test',
            apiKey: 'test-api-key',
            tlsConfig: new ConfigTls(disabled: false),
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
    }

    #[\Testo\Test]
    public function testToServiceClientThrowsExceptionWithoutAddress(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: null,
            namespace: 'test',
            apiKey: null,
        );

        // Assert (before Act for exceptions)
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Address is required to create ServiceClient');

        // Act
        $profile->toServiceClient();
    }

    #[\Testo\Test]
    public function testToClientOptionsWithNamespace(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'custom-namespace',
            apiKey: null,
        );

        // Act
        $options = $profile->toClientOptions();

        // Assert
        \Testo\Assert::instanceOf($options, ClientOptions::class);
        \Testo\Assert::same($options->namespace, 'custom-namespace');
    }

    #[\Testo\Test]
    public function testToClientOptionsWithoutNamespace(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: null,
            apiKey: null,
        );

        // Act
        $options = $profile->toClientOptions();

        // Assert
        \Testo\Assert::instanceOf($options, ClientOptions::class);
        \Testo\Assert::same($options->namespace, ClientOptions::DEFAULT_NAMESPACE);
    }

    #[\Testo\Test]
    public function testConfigProfileNormalizesEmptyStringsToNull(): void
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
    public function testConfigProfileKeepsNonEmptyStrings(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test-namespace',
            apiKey: 'test-key',
        );

        // Assert
        \Testo\Assert::same($profile->address, '127.0.0.1:7233');
        \Testo\Assert::same($profile->namespace, 'test-namespace');
        \Testo\Assert::same($profile->apiKey, 'test-key');
    }

    #[\Testo\Test]
    public function testProfilesPropertyIsReadonly(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            TOML;
        $config = ConfigClient::loadFromToml($toml);

        // Assert
        \Testo\Assert::array($config->profiles);
        \Testo\Assert::count($config->profiles, 1);
        \Testo\Assert::array($config->profiles)->hasKeys('default');
    }

    #[\Testo\Test]
    public function testGrpcMetadataKeysNormalizedToLowercase(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test',
            apiKey: null,
            grpcMeta: [
                'temporal-namespace' => 'value1',
                'TEMPORAL_CLIENT' => 'value2',
                'Custom_Header' => 'value3',
            ],
        );

        // Assert
        \Testo\Assert::array($profile->grpcMeta)->hasKeys('temporal-namespace');
        \Testo\Assert::array($profile->grpcMeta)->hasKeys('temporal_client');
        \Testo\Assert::array($profile->grpcMeta)->hasKeys('custom_header');
        \Testo\Assert::same($profile->grpcMeta['temporal-namespace'], ['value1']);
        \Testo\Assert::same($profile->grpcMeta['temporal_client'], ['value2']);
        \Testo\Assert::same($profile->grpcMeta['custom_header'], ['value3']);
    }

    #[\Testo\Test]
    public function testGrpcMetadataStringValuesConvertedToArrays(): void
    {
        // Arrange & Act
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test',
            apiKey: null,
            grpcMeta: [
                'String-Value' => 'single',
                'Array-Value' => ['multiple', 'values'],
            ],
        );

        // Assert
        \Testo\Assert::same($profile->grpcMeta['string-value'], ['single']);
        \Testo\Assert::same($profile->grpcMeta['array-value'], ['multiple', 'values']);
    }

    #[\Testo\Test]
    public function testGrpcMetadataMergeWithNormalization(): void
    {
        // Arrange
        $profile1 = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test',
            apiKey: null,
            grpcMeta: [
                'temporal-namespace' => 'value1',
                'custom-header' => 'base',
            ],
        );

        $profile2 = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            grpcMeta: [
                'TEMPORAL_NAMESPACE' => 'value2',  // Same key, different case - should replace
                'New-Header' => 'new',
            ],
        );

        // Act
        $merged = $profile1->mergeWith($profile2);

        // Assert
        \Testo\Assert::array($merged->grpcMeta)->hasKeys('temporal_namespace');
        \Testo\Assert::array($merged->grpcMeta)->hasKeys('custom-header');
        \Testo\Assert::array($merged->grpcMeta)->hasKeys('new-header');
        // Values should be replaced for same key (case-insensitive)
        \Testo\Assert::same($merged->grpcMeta['temporal_namespace'], ['value2']);
        \Testo\Assert::same($merged->grpcMeta['custom-header'], ['base']);
        \Testo\Assert::same($merged->grpcMeta['new-header'], ['new']);
    }

    #[\Testo\Test]
    public function testGrpcMetadataMergeReplacesValues(): void
    {
        // Arrange
        $profile1 = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test',
            apiKey: null,
            grpcMeta: [
                'Header-One' => ['base1', 'base2'],
            ],
        );

        $profile2 = new ConfigProfile(
            address: null,
            namespace: null,
            apiKey: null,
            grpcMeta: [
                'header-one' => ['override1'],  // Same key, lowercase - should replace completely
            ],
        );

        // Act
        $merged = $profile1->mergeWith($profile2);

        // Assert
        \Testo\Assert::array($merged->grpcMeta)->hasKeys('header-one');
        \Testo\Assert::same($merged->grpcMeta['header-one'], ['override1']);
    }

    #[\Testo\Test]
    public function testToServiceClientWithGrpcMetadata(): void
    {
        // Arrange
        $profile = new ConfigProfile(
            address: '127.0.0.1:7233',
            namespace: 'test',
            apiKey: null,
            grpcMeta: [
                'custom-header' => 'custom-value',
            ],
        );

        // Act
        $client = $profile->toServiceClient();

        // Assert
        \Testo\Assert::instanceOf($client, ServiceClient::class);
        $context = $client->getContext();
        $metadata = $context->getMetadata();
        \Testo\Assert::array($metadata)->hasKeys('custom-header');
        \Testo\Assert::same($metadata['custom-header'], ['custom-value']);
    }

    #[\Testo\Test]
    public function testLoadThrowsExceptionWhenCodecIsConfiguredInToml(): void
    {
        // Arrange
        $toml = <<<'TOML'
            [profile.default]
            address = "127.0.0.1:7233"
            [profile.default.codec]
            endpoint = "https://codec.example.com"
            TOML;

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigClient::load(
            profileName: 'default',
            configFile: $toml,
            env: $this->env,
        );
    }

    #[\Testo\Test]
    public function testLoadThrowsExceptionWhenCodecIsConfiguredInEnv(): void
    {
        // Arrange
        $this->env['TEMPORAL_ADDRESS'] = '127.0.0.1:7233';
        $this->env['TEMPORAL_CODEC_ENDPOINT'] = 'https://codec.example.com';

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigClient::load(
            profileName: 'default',
            configFile: null,
            env: $this->env,
        );
    }

    #[\Testo\Test]
    public function testLoadFromEnvThrowsExceptionWhenCodecIsConfigured(): void
    {
        // Arrange
        $this->env['TEMPORAL_ADDRESS'] = '127.0.0.1:7233';
        $this->env['TEMPORAL_CODEC_AUTH'] = 'Bearer token123';

        // Assert
        \Testo\Expect::exception(CodecNotSupportedException::class)->withMessageContaining('Remote codec configuration is not supported in the PHP SDK');

        // Act
        ConfigClient::loadFromEnv($this->env);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithSingleProfile(): void
    {
        // Arrange: Load from TOML
        $originalToml = <<<'TOML'
            [profile.default]
            address = "localhost:7233"
            namespace = "default-namespace"
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify profile matches
        \Testo\Assert::true($roundTrip->hasProfile('default'));
        $profile = $roundTrip->getProfile('default');
        \Testo\Assert::same($profile->address, 'localhost:7233');
        \Testo\Assert::same($profile->namespace, 'default-namespace');
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithMultipleProfiles(): void
    {
        // Arrange: Load from TOML with multiple profiles
        $originalToml = <<<'TOML'
            [profile.dev]
            address = "dev.example.com:7233"
            namespace = "dev-namespace"

            [profile.staging]
            address = "staging.example.com:7233"
            namespace = "staging-namespace"
            api_key = "staging-key"

            [profile.prod]
            address = "prod.example.com:7233"
            namespace = "prod-namespace"
            api_key = "prod-key"
            [profile.prod.tls]
            server_name = "prod-server"
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify all profiles match
        \Testo\Assert::count($roundTrip->profiles, 3);

        $dev = $roundTrip->getProfile('dev');
        \Testo\Assert::same($dev->address, 'dev.example.com:7233');
        \Testo\Assert::same($dev->namespace, 'dev-namespace');
        \Testo\Assert::null($dev->apiKey);

        $staging = $roundTrip->getProfile('staging');
        \Testo\Assert::same($staging->address, 'staging.example.com:7233');
        \Testo\Assert::same($staging->namespace, 'staging-namespace');
        \Testo\Assert::same($staging->apiKey, 'staging-key');

        $prod = $roundTrip->getProfile('prod');
        \Testo\Assert::same($prod->address, 'prod.example.com:7233');
        \Testo\Assert::same($prod->namespace, 'prod-namespace');
        \Testo\Assert::same($prod->apiKey, 'prod-key');
        \Testo\Assert::same($prod->tlsConfig->serverName, 'prod-server');
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithComplexTlsConfig(): void
    {
        // Arrange: Load profile with full TLS configuration
        $originalToml = <<<'TOML'
            [profile.secure]
            address = "secure.example.com:7233"
            namespace = "secure-namespace"
            [profile.secure.tls]
            server_ca_cert_data = "ca-cert-content"
            client_cert_data = "client-cert-content"
            client_key_data = "client-key-content"
            server_name = "custom-server"
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify TLS configuration is preserved
        $profile = $roundTrip->getProfile('secure');
        \Testo\Assert::same($profile->address, 'secure.example.com:7233');
        \Testo\Assert::same($profile->namespace, 'secure-namespace');
        \Testo\Assert::instanceOf($profile->tlsConfig, ConfigTls::class);
        \Testo\Assert::same($profile->tlsConfig->rootCerts, 'ca-cert-content');
        \Testo\Assert::same($profile->tlsConfig->certChain, 'client-cert-content');
        \Testo\Assert::same($profile->tlsConfig->privateKey, 'client-key-content');
        \Testo\Assert::same($profile->tlsConfig->serverName, 'custom-server');
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithGrpcMetadata(): void
    {
        // Arrange: Load profile with gRPC metadata
        $originalToml = <<<'TOML'
            [profile.with_meta]
            address = "meta.example.com:7233"
            namespace = "meta-namespace"
            [profile.with_meta.grpc_meta]
            authorization = "Bearer token123"
            x-custom-header = "custom-value"
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify gRPC metadata is preserved
        $profile = $roundTrip->getProfile('with_meta');
        \Testo\Assert::same($profile->address, 'meta.example.com:7233');
        \Testo\Assert::same($profile->namespace, 'meta-namespace');
        \Testo\Assert::array($profile->grpcMeta)->hasKeys('authorization');
        \Testo\Assert::same($profile->grpcMeta['authorization'], ['Bearer token123']);
        \Testo\Assert::array($profile->grpcMeta)->hasKeys('x-custom-header');
        \Testo\Assert::same($profile->grpcMeta['x-custom-header'], ['custom-value']);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithTlsDisabled(): void
    {
        // Arrange: Load profile with explicitly disabled TLS
        $originalToml = <<<'TOML'
            [profile.no_tls]
            address = "localhost:7233"
            namespace = "local"
            [profile.no_tls.tls]
            disabled = true
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify TLS remains disabled
        $profile = $roundTrip->getProfile('no_tls');
        \Testo\Assert::same($profile->address, 'localhost:7233');
        \Testo\Assert::true($profile->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithApiKeyEnablesTls(): void
    {
        // Arrange: Load profile with API key (auto-enables TLS)
        $originalToml = <<<'TOML'
            [profile.cloud]
            address = "cloud.example.com:7233"
            namespace = "cloud-namespace"
            api_key = "cloud-api-key"
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify TLS is enabled and API key is preserved
        $profile = $roundTrip->getProfile('cloud');
        \Testo\Assert::same($profile->address, 'cloud.example.com:7233');
        \Testo\Assert::same($profile->namespace, 'cloud-namespace');
        \Testo\Assert::same($profile->apiKey, 'cloud-api-key');
        \Testo\Assert::false($profile->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripPreservesCaseInsensitiveProfileNames(): void
    {
        // Arrange: Load profiles with various case names
        $originalToml = <<<'TOML'
            [profile.Default]
            address = "default.example.com:7233"

            [profile.PRODUCTION]
            address = "prod.example.com:7233"

            [profile.MixedCase]
            address = "mixed.example.com:7233"
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: All profiles accessible (case-insensitive)
        \Testo\Assert::count($roundTrip->profiles, 3);
        \Testo\Assert::true($roundTrip->hasProfile('default'));
        \Testo\Assert::true($roundTrip->hasProfile('Default'));
        \Testo\Assert::true($roundTrip->hasProfile('production'));
        \Testo\Assert::true($roundTrip->hasProfile('PRODUCTION'));
        \Testo\Assert::true($roundTrip->hasProfile('mixedcase'));
        \Testo\Assert::true($roundTrip->hasProfile('MixedCase'));
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithMinimalProfile(): void
    {
        // Arrange: Load minimal profile (just address)
        $originalToml = <<<'TOML'
            [profile.minimal]
            address = "minimal.example.com:7233"
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify minimal profile is preserved
        $profile = $roundTrip->getProfile('minimal');
        \Testo\Assert::same($profile->address, 'minimal.example.com:7233');
        \Testo\Assert::null($profile->namespace);
        \Testo\Assert::null($profile->apiKey);
        \Testo\Assert::true($profile->tlsConfig->disabled);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithEmptyGrpcMeta(): void
    {
        // Arrange: Load profile with empty grpc_meta section
        $originalToml = <<<'TOML'
            [profile.empty_meta]
            address = "empty.example.com:7233"
            [profile.empty_meta.grpc_meta]
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify empty metadata is preserved
        $profile = $roundTrip->getProfile('empty_meta');
        \Testo\Assert::same($profile->address, 'empty.example.com:7233');
        \Testo\Assert::same($profile->grpcMeta, []);
    }

    #[\Testo\Test]
    public function testToTomlRoundTripWithAllFeatures(): void
    {
        // Arrange: Load profile with all possible features
        $originalToml = <<<'TOML'
            [profile.full]
            address = "full.example.com:7233"
            namespace = "full-namespace"
            api_key = "full-api-key"
            [profile.full.tls]
            server_ca_cert_data = "full-ca-data"
            client_cert_data = "full-cert-data"
            client_key_data = "full-key-data"
            server_name = "full-server"
            [profile.full.grpc_meta]
            authorization = "Bearer full-token"
            x-custom-1 = "value1"
            x-custom-2 = "value2"
            TOML;
        $original = ConfigClient::loadFromToml($originalToml);

        // Act: Convert to TOML and reload
        $tomlString = $original->toToml();
        $roundTrip = ConfigClient::loadFromToml($tomlString);

        // Assert: Verify all features are preserved
        $profile = $roundTrip->getProfile('full');

        // Basic fields
        \Testo\Assert::same($profile->address, 'full.example.com:7233');
        \Testo\Assert::same($profile->namespace, 'full-namespace');
        \Testo\Assert::same($profile->apiKey, 'full-api-key');

        // TLS config
        \Testo\Assert::false($profile->tlsConfig->disabled);
        \Testo\Assert::same($profile->tlsConfig->rootCerts, 'full-ca-data');
        \Testo\Assert::same($profile->tlsConfig->certChain, 'full-cert-data');
        \Testo\Assert::same($profile->tlsConfig->privateKey, 'full-key-data');
        \Testo\Assert::same($profile->tlsConfig->serverName, 'full-server');

        // gRPC metadata
        \Testo\Assert::count($profile->grpcMeta, 3);
        \Testo\Assert::same($profile->grpcMeta['authorization'], ['Bearer full-token']);
        \Testo\Assert::same($profile->grpcMeta['x-custom-1'], ['value1']);
        \Testo\Assert::same($profile->grpcMeta['x-custom-2'], ['value2']);
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        // Arrange (common setup)
        $this->env = [];
    }
}
