<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Common;

use Temporal\Client\ClientOptions;
use Temporal\Common\PayloadLimitOptions;

final class PayloadLimitOptionsTestCase
{
    #[\Testo\Test]
    public function testDefaults(): void
    {
        $options = PayloadLimitOptions::new();

        \Testo\Assert::same($options->payloadSizeWarning, 512 * 1024);
        \Testo\Assert::same($options->memoSizeWarning, 2 * 1024);
        \Testo\Assert::true($options->isEnabled());
    }

    #[\Testo\Test]
    public function testUnsetLimitsMeanTheDefaultOnes(): void
    {
        \Testo\Assert::null((new ClientOptions())->payloadLimits);
        \Testo\Assert::null((new ClientOptions())->withPayloadLimits(PayloadLimitOptions::new())->withPayloadLimits(null)->payloadLimits);
    }

    #[\Testo\Test]
    public function testWithersAreImmutable(): void
    {
        $options = PayloadLimitOptions::new();

        $result = $options->withPayloadSizeWarning(1024)->withMemoSizeWarning(64);

        \Testo\Assert::notSame($result, $options);
        \Testo\Assert::same($options->payloadSizeWarning, 512 * 1024);
        \Testo\Assert::same($result->payloadSizeWarning, 1024);
        \Testo\Assert::same($result->memoSizeWarning, 64);
    }

    #[\Testo\Test]
    public function testNullDisablesSingleWarning(): void
    {
        $options = PayloadLimitOptions::new()->withPayloadSizeWarning(null);

        \Testo\Assert::null($options->payloadSizeWarning);
        \Testo\Assert::true($options->isEnabled(), 'Memo warning is still enabled.');
    }

    #[\Testo\Test]
    public function testNullDisablesAllWarnings(): void
    {
        $options = PayloadLimitOptions::new()
            ->withPayloadSizeWarning(null)
            ->withMemoSizeWarning(null);

        \Testo\Assert::false($options->isEnabled());
    }

    #[\Testo\Test]
    public function testDisabledHasNoLimits(): void
    {
        $options = PayloadLimitOptions::disabled();

        \Testo\Assert::null($options->payloadSizeWarning);
        \Testo\Assert::null($options->memoSizeWarning);
        \Testo\Assert::false($options->isEnabled());
    }

    #[\Testo\Test]
    public function testClientOptionsWitherDoesNotMutateTheSource(): void
    {
        $options = new ClientOptions();
        $limits = PayloadLimitOptions::new()->withPayloadSizeWarning(1024);

        $result = $options->withPayloadLimits($limits);

        \Testo\Assert::notSame($result, $options);
        \Testo\Assert::same($result->payloadLimits, $limits);
        \Testo\Assert::null($options->payloadLimits);
    }


    #[\Testo\Test]
    public function testClientOptionsDisableLimits(): void
    {
        $options = (new ClientOptions())->withPayloadLimits(PayloadLimitOptions::disabled());

        \Testo\Assert::false($options->payloadLimits?->isEnabled());
    }

    /**
     * @return iterable<array-key, array{int}>
     */
    public static function nonPositiveValues(): iterable
    {
        yield [0];
        yield [-1];
    }

    #[\Testo\Data\DataProvider('nonPositiveValues')]
    #[\Testo\Test]
    public function testPayloadWarningRejectsNonPositive(int $value): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('`payloadSizeWarning` must be a positive number of bytes');

        PayloadLimitOptions::new()->withPayloadSizeWarning($value);
    }

    #[\Testo\Data\DataProvider('nonPositiveValues')]
    #[\Testo\Test]
    public function testMemoWarningRejectsNonPositive(int $value): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('`memoSizeWarning` must be a positive number of bytes');

        PayloadLimitOptions::new()->withMemoSizeWarning($value);
    }
}
