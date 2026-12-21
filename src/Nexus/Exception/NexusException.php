<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Nexus\Exception;

/**
 * Root exception for the errors of the Nexus RPC SDK, except {@see HandlerException}.
 *
 * HandlerException extends TemporalFailure, because the caller receives it as a decoded failure.
 */
class NexusException extends \RuntimeException {}
