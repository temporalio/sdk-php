<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ContextWorkflow
{
    #[WorkflowMethod('Context')]
    public function run(string $name)
    {
        $context = Workflow::getCurrentContext();
        $context->setCurrentDetails('started');
        $language = $context->getHeader()->getValue('language') ?? 'en';
        yield $context->timer(5);
        yield Workflow::getCurrentContext()->timer(6);

        return [$language, $context->getInput(), Workflow::getLastCompletionResult(), $context->getCurrentDetails(), Workflow::getUpdateContext()];
    }
}
