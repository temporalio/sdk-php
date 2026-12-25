<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FixedMessagesWorkflow
{
    #[WorkflowMethod('FixedMessages')]
    public function run()
    {
        yield Workflow::timer(1);
        $result = [];
        try {
            throw new FixedMessage();
        } catch (FixedMessage $error) {
            $result[] = $error->getMessage();
        }
        try {
            throw new SwappedMessage('first', 'second');
        } catch (SwappedMessage $error) {
            $result[] = $error->getMessage();
        }

        throw new InheritedMessage(new \RuntimeException(implode(',', $result)));
    }
}
