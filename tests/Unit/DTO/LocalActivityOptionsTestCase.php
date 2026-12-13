<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Common\MethodRetry;
use Temporal\Common\RetryOptions;

class LocalActivityOptionsTestCase extends AbstractDTOMarshalling
{
    #[\Testo\Test]
    public function testMergeWithMethodRetryFillsDefaultRetryOptions(): void
    {
        $dto = LocalActivityOptions::new()
            ->withRetryOptions(RetryOptions::new())
            ->mergeWith(new MethodRetry(maximumAttempts: 5));

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 5);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryCreatesRetryOptionsWhenNull(): void
    {
        $dto = LocalActivityOptions::new()->mergeWith(new MethodRetry(maximumAttempts: 5));

        \Testo\Assert::notNull($dto->retryOptions);
        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 5);
    }

    #[\Testo\Test]
    public function testMergeWithMethodRetryKeepsUserDefinedFields(): void
    {
        $methodRetry = new MethodRetry(maximumAttempts: 5, maximumInterval: 30);
        $dto = LocalActivityOptions::new()
            ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1))
            ->mergeWith($methodRetry);

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 1);
        \Testo\Assert::same($dto->retryOptions->maximumInterval, $methodRetry->maximumInterval);
    }

    #[\Testo\Test]
    public function testMergeWithNullRetryDoesNotChangeRetryOptions(): void
    {
        $retry = RetryOptions::new()->withMaximumAttempts(7);
        $dto = LocalActivityOptions::new()->withRetryOptions($retry)->mergeWith(null);

        \Testo\Assert::same($dto->retryOptions->maximumAttempts, 7);
    }
}
