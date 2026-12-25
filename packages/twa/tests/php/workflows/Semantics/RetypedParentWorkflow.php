<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class Note
{
    protected $value = 1;

    public function write()
    {
        $this->value = 'text';
    }
}

final class LoudNote extends Note
{
    public function write()
    {
        parent::write();
    }

    public function isText(): bool
    {
        $this->write();

        return $this->value === 'text';
    }
}

#[WorkflowInterface]
final class RetypedParentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new LoudNote())->isText();
    }
}
