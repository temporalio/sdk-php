<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Interceptor\Trait;

use Temporal\Activity\ActivityInfo;
use Temporal\Interceptor\ActivityOutbound\GetInfoInput;
use Temporal\Interceptor\ActivityOutboundCallsInterceptor;

/**
 * Trait that provides a default interceptor implementation.
 *
 * @see ActivityOutboundCallsInterceptor
 */
trait ActivityOutboundCallsInterceptorTrait
{
    /**
     * Default implementation of the `getInfo` method.
     *
     * @see ActivityOutboundCallsInterceptor::getInfo()
     */
    public function getInfo(GetInfoInput $input, callable $next): ActivityInfo
    {
        return $next($input);
    }
}
