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
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\SerializationContext;

final class FailureConverter
{
    public static function mapFailureToException(
        Failure $failure,
        DataConverterInterface $converter,
        ?SerializationContext $context = null,
    ): TemporalFailure {
        return self::failureConverter($converter)->failureToException($failure, $converter, $context);
    }

    public static function mapExceptionToFailure(
        \Throwable $e,
        DataConverterInterface $converter,
        ?SerializationContext $context = null,
    ): Failure {
        return self::failureConverter($converter)->exceptionToFailure($e, $converter, $context);
    }

    private static function failureConverter(DataConverterInterface $converter): FailureConverterInterface
    {
        return $converter instanceof DataConverter
            ? $converter->getFailureConverter()
            : new DefaultFailureConverter();
    }
}
