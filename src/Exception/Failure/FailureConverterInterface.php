<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Exception\Failure;

use Temporal\Api\Failure\V1\Failure;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\SerializationContext;

interface FailureConverterInterface
{
    public function failureToException(
        Failure $failure,
        DataConverterInterface $converter,
        ?SerializationContext $context = null,
    ): TemporalFailure;

    public function exceptionToFailure(
        \Throwable $e,
        DataConverterInterface $converter,
        ?SerializationContext $context = null,
    ): Failure;
}
