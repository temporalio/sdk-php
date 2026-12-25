<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownConstantWorkflow
{
    private const NAME = 'a' . 'b';

    private static string $label = 'c' . 'd';

    private string $text = 'e' . 'f';

    #[WorkflowMethod('UnknownConstant')]
    public function run()
    {
        $label = self::$label;
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('send', [self::NAME, $label, $this->text]);

        return 'done';
    }
}
