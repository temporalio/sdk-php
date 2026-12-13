<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Temporal\Client\Common\RpcRetryOptions;
use Temporal\Common\RetryOptions;

class RpcRetryOptionsTestCase extends AbstractDTOMarshalling
{
    #[\Testo\Test]
    public function testWithCongestionInitialInterval(): void
    {
        $dto = new RpcRetryOptions();

        // Check default value
        \Testo\Assert::null($dto->congestionInitialInterval);

        $new = $dto->withCongestionInitialInterval('10 seconds');
        // Check immutable method
        \Testo\Assert::notSame($new, $dto);
        \Testo\Assert::null($dto->congestionInitialInterval);
        \Testo\Assert::instanceOf($new->congestionInitialInterval, \DateInterval::class);
        \Testo\Assert::equals($new->congestionInitialInterval->totalMilliseconds, 10_000);

        // Set null
        $new = $new->withCongestionInitialInterval(null);
        \Testo\Assert::null($new->congestionInitialInterval);
    }

    #[\Testo\Test]
    public function testWithCongestionInitialIntervalIncorrectValue(): void
    {
        $dto = new RpcRetryOptions();

        \Testo\Expect::exception(\InvalidArgumentException::class);

        $dto->withCongestionInitialInterval(false);
    }

    #[\Testo\Test]
    public function testMaximumJitterCoefficient(): void
    {
        $dto = new RpcRetryOptions();

        // Check default value
        \Testo\Assert::same($dto->maximumJitterCoefficient, 0.1);

        $new = $dto->withMaximumJitterCoefficient(0.5);
        // Check immutable method
        \Testo\Assert::notSame($new, $dto);
        \Testo\Assert::same($dto->maximumJitterCoefficient, 0.1);
        \Testo\Assert::same($new->maximumJitterCoefficient, 0.5);
    }

    #[\Testo\Test]
    public function testMaximumJitterCoefficientMaxLimits(): void
    {
        $dto = new RpcRetryOptions();

        \Testo\Expect::exception(\InvalidArgumentException::class);
        $dto->withMaximumJitterCoefficient(1.0);
    }

    #[\Testo\Test]
    public function testMaximumJitterCoefficientMinLimits(): void
    {
        $dto = new RpcRetryOptions();

        \Testo\Expect::exception(\InvalidArgumentException::class);
        $dto->withMaximumJitterCoefficient(-0.1);
    }

    #[\Testo\Test]
    public function testFromRetryOptions(): void
    {
        $policy = (new RetryOptions())
            ->withInitialInterval('5 seconds')
            ->withMaximumInterval('1 minute')
            ->withMaximumAttempts(10)
            ->withBackoffCoefficient(3.0)
            ->withNonRetryableExceptions(['RuntimeException']);

        $dto = RpcRetryOptions::fromRetryOptions($policy);

        \Testo\Assert::equals($dto->initialInterval->totalMilliseconds, 5_000);
        \Testo\Assert::equals($dto->maximumInterval->totalMilliseconds, 60_000);
        \Testo\Assert::equals($dto->maximumAttempts, 10);
        \Testo\Assert::equals($dto->backoffCoefficient, 3.0);
        \Testo\Assert::equals($dto->nonRetryableExceptions, ['RuntimeException']);
    }

    #[\Testo\Test]
    public function testFromSameRetryOptions(): void
    {
        $policy = (new RpcRetryOptions())
            ->withInitialInterval('5 seconds')
            ->withMaximumInterval('1 minute')
            ->withMaximumAttempts(10)
            ->withBackoffCoefficient(3.0)
            ->withNonRetryableExceptions(['RuntimeException']);

        $dto = RpcRetryOptions::fromRetryOptions($policy);

        \Testo\Assert::same($dto, $policy);
    }
}
