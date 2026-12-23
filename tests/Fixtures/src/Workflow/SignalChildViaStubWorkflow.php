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
class SignalChildViaStubWorkflow
{
    #[WorkflowMethod(name: 'SignalChildViaStubWorkflow')]
    public function handler(): int
    {
        // typed stub
        $simple = Workflow::newChildWorkflowStub(SimpleSignalledWorkflow::class);

        // start execution
        $call = Workflow::async(static fn() => $simple->handler());

        $simple->add(8);

        // expects 8
        return $call->await();
    }
}
