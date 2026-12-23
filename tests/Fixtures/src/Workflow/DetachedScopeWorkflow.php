<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;

#[Workflow\WorkflowInterface]
class DetachedScopeWorkflow
{
    #[WorkflowMethod]
    public function handler(): string
    {
        Workflow::asyncDetached(
            static function (): void {
                $context = Workflow::getCurrentContext();
                $context->await($context->timer(5000));
            },
        )->await();

        return 'ok';
    }
}
