<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class TextLabel
{
    public function __construct(private string $name)
    {
    }

    public function __toString(): string
    {
        return $this->text();
    }

    private function text(): string
    {
        return 'label ' . $this->name;
    }
}

#[WorkflowInterface]
final class UnknownTextWorkflow
{
    #[WorkflowMethod('UnknownText')]
    public function run()
    {
        $label = new TextLabel('a');
        $first = "x $label";
        $second = 'x' . $label;
        $third = \sprintf('x %s', $label);
        $fourth = (string) $label;
        $fifth = 'x';
        $fifth .= $label;
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('send', [$first, $second, $third, $fourth, $fifth]);

        return 'done';
    }
}
