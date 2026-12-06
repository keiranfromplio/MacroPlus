import * as aws from '@pulumi/aws';
import * as pulumi from '@pulumi/pulumi';
import { Queue } from '../../packages/resources';
import { stack } from '../../packages/shared';

const BASE_NAME = 'invoicing-drafting';

/** The literal payload the rule publishes. Must match `DraftingOperation::Sweep`. */
const SWEEP_PAYLOAD = JSON.stringify({ operation: 'sweep' });

type Args = {
  tags: { [key: string]: string };
};

/**
 * The queue the daily invoice drafting job runs on, and the schedule that
 * drives it.
 *
 * Once a day EventBridge puts a static sweep payload on the queue. A
 * cloud-storage-service task picks it up and fans one message back onto this
 * same queue per team with invoicing on; each team message fans out one per
 * customer with a recurring service, and the whole pool drafts those in
 * parallel. Every step is safe to repeat, so a redelivery or a missed day
 * heals itself on the next run.
 *
 * There is no consumer resource here: the workers are the service's own
 * tasks, which reach the queue through the `sqs:*` grant in its role.
 */
export class InvoicingDraftingQueue extends pulumi.ComponentResource {
  queue: aws.sqs.Queue;
  dlq: aws.sqs.Queue;
  rule: aws.cloudwatch.EventRule;

  constructor(
    name: string,
    args: Args,
    opts?: pulumi.ComponentResourceOptions
  ) {
    super('my:components:InvoicingDraftingQueue', name, {}, opts);
    const { tags } = args;

    const queue = new Queue(
      BASE_NAME,
      {
        tags,
        maxReceiveCount: 5,
        // A customer is one transaction of a few queries; a fan-out step is
        // a paged read plus a batch send per ten messages.
        visibilityTimeoutSeconds: 120,
      },
      { parent: this }
    );

    this.queue = queue.queue;
    this.dlq = queue.dlq;

    this.rule = new aws.cloudwatch.EventRule(
      `${BASE_NAME}-rule`,
      {
        name: `${BASE_NAME}-rule-${stack}`,
        // Daily, just after midnight UTC. Drafts open a month ahead, so the
        // hour does not matter to any team's time zone.
        scheduleExpression: 'cron(7 0 * * ? *)',
        tags,
      },
      { parent: this }
    );

    new aws.cloudwatch.EventTarget(
      `${BASE_NAME}-daily-target`,
      {
        rule: this.rule.name,
        arn: this.queue.arn,
        input: SWEEP_PAYLOAD,
      },
      { parent: this }
    );

    new aws.sqs.QueuePolicy(
      `${BASE_NAME}-queue-policy`,
      {
        queueUrl: this.queue.url,
        policy: pulumi
          .all([this.queue.arn, this.rule.arn])
          .apply(([queueArn, ruleArn]) =>
            JSON.stringify({
              Version: '2012-10-17',
              Statement: [
                {
                  Effect: 'Allow',
                  Principal: { Service: 'events.amazonaws.com' },
                  Action: 'sqs:SendMessage',
                  Resource: queueArn,
                  // Scoped to this rule so nothing else in EventBridge can
                  // trigger a sweep.
                  Condition: { ArnEquals: { 'aws:SourceArn': ruleArn } },
                },
              ],
            })
          ),
      },
      { parent: this }
    );
  }
}
