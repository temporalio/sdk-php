<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Nexus\Validation;

use Temporal\Nexus\Exception\InvalidArgumentException;

/**
 * Service name — printable non-whitespace ASCII (Nexus spec).
 *
 * @internal
 */
final class ServiceNameValidator
{
    /**
     * @codeCoverageIgnore
     */
    private function __construct() {}

    /**
     * @throws InvalidArgumentException
     *
     * @psalm-mutation-free
     */
    public static function assert(string $name): void
    {
        PrintableAsciiValidator::assert($name, 'Service Name');
        ReservedPrefixValidator::assert($name, 'Service Name');
    }
}
