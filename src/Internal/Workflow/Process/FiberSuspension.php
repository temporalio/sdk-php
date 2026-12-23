<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow\Process;

use React\Promise\PromiseInterface;
use Temporal\Exception\InvalidSuspendException;

/**
 * @internal
 * @psalm-internal Temporal
 */
final class FiberSuspension
{
    public function __construct(
        public readonly PromiseInterface $promise,
    ) {}

    public static function unsupported(mixed $suspended): InvalidSuspendException
    {
        $type = \get_debug_type($suspended);

        return new InvalidSuspendException(
            "A workflow Fiber suspended with a value of type `$type` that is not part of the workflow " .
            'suspension protocol. This usually means a non-workflow asynchronous API was called inside ' .
            'the workflow body. Use the Temporal workflow API instead.',
        );
    }
}
