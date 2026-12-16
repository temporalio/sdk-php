<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Interceptor;

use Temporal\Activity\ActivityInfo;
use Temporal\Interceptor\ActivityOutbound\GetInfoInput;
use Temporal\Interceptor\Trait\ActivityOutboundCallsInterceptorTrait;
use Temporal\Internal\Interceptor\Interceptor;

/**
 * It's recommended to use `ActivityOutboundCallsInterceptorTrait` when implementing this interface because
 * the interface might be extended in the future. The trait will provide forward compatibility.
 *
 * @see ActivityOutboundCallsInterceptorTrait
 */
interface ActivityOutboundCallsInterceptor extends Interceptor
{
    /**
     * @param callable(GetInfoInput): ActivityInfo $next
     */
    public function getInfo(GetInfoInput $input, callable $next): ActivityInfo;
}
